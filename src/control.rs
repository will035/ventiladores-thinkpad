use std::{
    fs::{self, OpenOptions},
    io::{self, BufRead, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: i32) {
    STOP.store(true, Ordering::Relaxed);
}
extern "C" {
    fn flock(fd: i32, op: i32) -> i32;
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    fn geteuid() -> u32;
}
const FAN: &str = "/proc/acpi/ibm/fan";
fn service(action: &str) -> io::Result<()> {
    if Command::new("/usr/bin/systemctl")
        .args([action, "--quiet", "thinkfan.service"])
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(io::Error::other(format!("Thinkfan: falló {action}")))
    }
}
fn restore() -> io::Result<()> {
    let firmware = fs::write(FAN, "level auto\n");
    service("start")?;
    service("is-active")?;
    firmware?;
    writeln!(
        io::stdout(),
        "Thinkfan activo. Control automático restaurado."
    )
}
pub fn run(mode: &str, seconds: u64) -> io::Result<()> {
    if unsafe { geteuid() } != 0
        || super::read("/sys/module/thinkpad_acpi/parameters/fan_control").as_deref() != Some("Y")
    {
        return Err(io::Error::other(
            "Se requiere autorización y control ThinkPad habilitado.",
        ));
    }
    let lock = OpenOptions::new()
        .append(true)
        .create(true)
        .custom_flags(0o400000)
        .open("/run/lock/t14s-manual-fan.lock")?;
    if unsafe { flock(lock.as_raw_fd(), 6) } != 0 {
        return Err(io::Error::other("Otro proceso controla el ventilador."));
    }
    if mode == "auto" {
        return restore();
    }
    service("is-active")?;
    for sig in [1, 2, 15] {
        unsafe {
            signal(sig, stop);
        }
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = io::stdin().lock().read_line(&mut String::new());
        let _ = tx.send(());
    });
    let result = (|| {
        service("stop")?;
        fs::write(FAN, "watchdog 15\n")?;
        let start = Instant::now();
        let mut first = true;
        while !STOP.load(Ordering::Relaxed) && (seconds == 0 || start.elapsed().as_secs() < seconds)
        {
            fs::write(
                FAN,
                if mode == "turbo" {
                    "level full-speed\n"
                } else {
                    "level 7\n"
                },
            )?;
            if first {
                writeln!(io::stdout(), "Sesión manual activa.")?;
                first = false;
            }
            if !matches!(
                rx.recv_timeout(Duration::from_secs(2)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
        Ok(())
    })();
    restore()?;
    result
}
