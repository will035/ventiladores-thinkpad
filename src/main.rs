use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant},
};

fn read(path: impl AsRef<Path>) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

#[derive(Default)]
struct Sample {
    fans: BTreeMap<String, i64>,
    temps: BTreeMap<String, f64>,
    level: String,
}
fn scan() -> Sample {
    let mut sample = Sample::default();
    for chip in fs::read_dir("/sys/class/hwmon")
        .into_iter()
        .flatten()
        .flatten()
    {
        let dir = chip.path();
        let id = chip.file_name().to_string_lossy().into_owned();
        let name = read(dir.join("name")).unwrap_or_else(|| id.clone());
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let filename = file.file_name();
            let Some(channel) = filename.to_str().and_then(|n| n.strip_suffix("_input")) else {
                continue;
            };
            let Some(value) = read(file.path()).and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            let label =
                read(dir.join(format!("{channel}_label"))).unwrap_or_else(|| channel.into());
            let key = format!("{name} · {label} [{id}/{channel}]");
            if channel.starts_with("fan") && value >= 0 {
                sample.fans.insert(key, value);
            } else if channel.starts_with("temp") {
                sample.temps.insert(key, value as f64 / 1000.0);
            }
        }
    }
    if let Some(info) = read("/proc/acpi/ibm/fan") {
        for line in info.lines() {
            if let Some(level) = line.strip_prefix("level:") {
                sample.level = level.trim().into();
            }
        }
    }
    sample
}

fn field(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], " ")
}
type History = BTreeMap<String, VecDeque<(Instant, i64)>>;
fn report(history: &mut History) -> String {
    let s = scan();
    let now = Instant::now();
    let model = read("/sys/class/dmi/id/product_version").unwrap_or_else(|| "Equipo Linux".into());
    let supported = read("/sys/module/thinkpad_acpi/parameters/fan_control").as_deref()
        == Some("Y")
        && !s.level.is_empty();
    let mut out = format!(
        "equipo\t{}\t{}\t{}\n",
        field(&model),
        field(&s.level),
        supported
    );
    history.retain(|name, _| s.fans.contains_key(name));
    for (name, rpm) in s.fans {
        let h = history.entry(name.clone()).or_default();
        h.push_back((now, rpm));
        while h
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) >= Duration::from_secs(60))
        {
            h.pop_front();
        }
        let values: Vec<i64> = h.iter().map(|(_, v)| *v).collect();
        let series = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&format!(
            "fan\t{}\t{rpm}\t{}\t{}\t{}\t{series}\n",
            field(&name),
            values.iter().min().unwrap(),
            values.iter().sum::<i64>() / values.len() as i64,
            values.iter().max().unwrap()
        ));
    }
    for (name, temp) in s.temps {
        out.push_str(&format!("temp\t{}\t{temp:.1}\n", field(&name)));
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            let exe = env::current_exe().expect("ruta del ejecutable");
            eprintln!(
                "{}",
                Command::new("/usr/bin/python3")
                    .arg("-I")
                    .arg("-c")
                    .arg(include_str!("interfaz.py"))
                    .arg(exe)
                    .exec()
            );
        }
        Some("monitor" | "diagnostico") => {
            let mut history = History::new();
            loop {
                let mut out = io::stdout().lock();
                if writeln!(out, "{}fin", report(&mut history))
                    .and_then(|_| out.flush())
                    .is_err()
                    || args[0] == "diagnostico"
                {
                    return ExitCode::SUCCESS;
                }
                drop(out);
                thread::sleep(Duration::from_secs(2));
            }
        }
        Some("control")
            if args.len() == 3
                && matches!(args[1].as_str(), "max" | "turbo" | "auto")
                && matches!(args[2].as_str(), "0" | "60" | "180" | "300") =>
        {
            eprintln!(
                "{}",
                Command::new("/usr/bin/pkexec")
                    .args([
                        "/usr/bin/bash",
                        "-c",
                        include_str!("control.sh"),
                        "ventiladores",
                        &args[1],
                        &args[2]
                    ])
                    .exec()
            );
        }
        _ => eprintln!(
            "Uso: ventiladores [diagnostico | monitor | control max|turbo|auto 0|60|180|300]"
        ),
    }
    ExitCode::FAILURE
}
