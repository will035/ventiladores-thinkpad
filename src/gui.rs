// GTK owns the widget tree. All GTK calls run on the thread that initializes it.
use std::{
    ffi::{c_char, c_void, CString},
    io::{BufRead, BufReader},
    process::{Child, Command, ExitCode, Stdio},
    ptr,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
type Widget = *mut c_void;
#[link(name = "libgtk-4.so.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gtk_css_provider_new() -> Widget;
    fn gtk_css_provider_load_from_data(provider: Widget, data: *const c_char, len: isize);
    fn gtk_style_context_add_provider_for_display(display: Widget, provider: Widget, priority: u32);
    fn gdk_display_get_default() -> Widget;
    fn gtk_init_check() -> i32;
    fn gtk_window_new() -> Widget;
    fn gtk_window_set_title(w: Widget, s: *const c_char);
    fn gtk_window_set_default_size(w: Widget, x: i32, y: i32);
    fn gtk_window_set_hide_on_close(w: Widget, yes: i32);
    fn gtk_window_set_child(w: Widget, c: Widget);
    fn gtk_window_present(w: Widget);
    fn gtk_widget_get_visible(w: Widget) -> i32;
    fn gtk_scrolled_window_new() -> Widget;
    fn gtk_scrolled_window_set_child(w: Widget, c: Widget);
    fn gtk_box_new(o: i32, s: i32) -> Widget;
    fn gtk_box_append(w: Widget, c: Widget);
    fn gtk_label_new(s: *const c_char) -> Widget;
    fn gtk_label_set_text(w: Widget, s: *const c_char);
    fn gtk_label_set_xalign(w: Widget, x: f32);
    fn gtk_label_set_wrap(w: Widget, v: i32);
    fn gtk_widget_add_css_class(w: Widget, s: *const c_char);
    fn gtk_widget_set_margin_top(w: Widget, v: i32);
    fn gtk_widget_set_margin_bottom(w: Widget, v: i32);
    fn gtk_widget_set_margin_start(w: Widget, v: i32);
    fn gtk_widget_set_margin_end(w: Widget, v: i32);
    fn gtk_check_button_new_with_label(s: *const c_char) -> Widget;
    fn gtk_check_button_get_active(w: Widget) -> i32;
    fn gtk_button_new_with_label(s: *const c_char) -> Widget;
    fn gtk_widget_set_sensitive(w: Widget, v: i32);
    fn gtk_expander_new(s: *const c_char) -> Widget;
    fn gtk_expander_set_child(w: Widget, c: Widget);
}
#[link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn g_main_context_iteration(ctx: Widget, block: i32) -> i32;
}
#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn g_signal_connect_data(
        w: Widget,
        s: *const c_char,
        cb: extern "C" fn(Widget, Widget),
        data: Widget,
        destroy: Widget,
        flags: u32,
    ) -> u64;
}
use std::sync::atomic::{AtomicU8, Ordering};
static ACTION: AtomicU8 = AtomicU8::new(0);
extern "C" fn clicked(_: Widget, data: Widget) {
    ACTION.store(data as usize as u8, Ordering::Relaxed);
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap()
}
unsafe fn label(parent: Widget, s: &str) -> Widget {
    let w = gtk_label_new(c(s).as_ptr());
    gtk_label_set_xalign(w, 0.0);
    gtk_label_set_wrap(w, 1);
    gtk_box_append(parent, w);
    w
}
unsafe fn button(parent: Widget, s: &str, id: usize) -> Widget {
    let w = gtk_button_new_with_label(c(s).as_ptr());
    gtk_box_append(parent, w);
    g_signal_connect_data(
        w,
        c("clicked").as_ptr(),
        clicked,
        id as Widget,
        ptr::null_mut(),
        0,
    );
    w
}
unsafe fn text(w: Widget, s: &str) {
    gtk_label_set_text(w, c(s).as_ptr());
}
struct Session {
    child: Child,
    messages: mpsc::Receiver<String>,
}
fn launch(mode: &str) -> std::io::Result<Session> {
    let mut child = Command::new(std::env::current_exe()?)
        .args(["control", mode, "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (tx, messages) = mpsc::channel();
    fn listen(pipe: impl std::io::Read + Send + 'static, tx: mpsc::Sender<String>) {
        thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    listen(child.stdout.take().unwrap(), tx.clone());
    listen(child.stderr.take().unwrap(), tx);
    Ok(Session { child, messages })
}
pub fn run() -> ExitCode {
    unsafe {
        if gtk_init_check() == 0 {
            eprintln!("No se pudo abrir la pantalla.");
            return ExitCode::FAILURE;
        }
        let provider = gtk_css_provider_new();
        let style=c("window { background: #14242a; color: #edf7f5; } .card { background: #20353b; padding: 16px; border-radius: 14px; } .fan { color: #8de1cf; font-size: 16px; } button { border-radius: 8px; }");
        gtk_css_provider_load_from_data(provider, style.as_ptr(), -1);
        gtk_style_context_add_provider_for_display(gdk_display_get_default(), provider, 600);
        let w = gtk_window_new();
        gtk_window_set_title(w, c("Ventiladores").as_ptr());
        gtk_window_set_default_size(w, 660, 610);
        gtk_window_set_hide_on_close(w, 1);
        let scroll = gtk_scrolled_window_new();
        gtk_window_set_child(w, scroll);
        let pane = gtk_box_new(1, 14);
        gtk_scrolled_window_set_child(scroll, pane);
        for set in [
            gtk_widget_set_margin_start,
            gtk_widget_set_margin_end,
            gtk_widget_set_margin_top,
            gtk_widget_set_margin_bottom,
        ] {
            set(pane, 24);
        }
        gtk_widget_add_css_class(label(pane, "Ventiladores"), c("title-1").as_ptr());
        let model = label(pane, "");
        let fans = label(pane, "");
        for class in ["card", "fan"] {
            gtk_widget_add_css_class(fans, c(class).as_ptr());
        }
        gtk_widget_add_css_class(fans, c("monospace").as_ptr());
        gtk_widget_add_css_class(
            label(pane, "Control del ventilador ThinkPad"),
            c("title-2").as_ptr(),
        );
        let turbo = gtk_check_button_new_with_label(c("Turbo · velocidad completa").as_ptr());
        gtk_box_append(pane, turbo);
        label(pane,"Con Turbo desactivado se usa el máximo normal (nivel 7). Turbo puede superar la velocidad nominal.");
        let row = gtk_box_new(0, 8);
        gtk_box_append(pane, row);
        let start = button(row, "Iniciar sesión manual", 1);
        let auto = button(row, "Volver a automático", 2);
        let status = label(pane, "Lectura de sensores activa.");
        let exp = gtk_expander_new(c("Sensores de temperatura").as_ptr());
        gtk_box_append(pane, exp);
        let temps = gtk_label_new(ptr::null());
        gtk_label_set_xalign(temps, 0.0);
        gtk_expander_set_child(exp, temps);
        let mut history = super::History::new();
        let mut last = None;
        let mut session: Option<Session> = None;
        let mut supported = false;
        gtk_window_present(w);
        while gtk_widget_get_visible(w) != 0 {
            while g_main_context_iteration(ptr::null_mut(), 0) != 0 {}
            if gtk_widget_get_visible(w) == 0 {
                break;
            }
            if last.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(2)) {
                let mut readings = Vec::new();
                let mut sensors = Vec::new();
                for line in super::report(&mut history).lines() {
                    let f: Vec<_> = line.split('\t').collect();
                    match f.as_slice() {
                        ["equipo", name, level, ok] => {
                            text(model, &format!("{name}   ·   Nivel actual: {level}"));
                            supported = *ok == "true";
                        }
                        ["fan", name, rpm, min, avg, max, series] => {
                            let top =
                                (max.parse::<f64>().unwrap_or(1.) / 1000.).ceil().max(1.) * 1000.;
                            let bars: String = series
                                .split(',')
                                .filter_map(|v| v.parse::<f64>().ok())
                                .map(|v| {
                                    ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                                        [((7. * v / top).round() as usize).min(7)]
                                })
                                .collect();
                            readings.push(format!("{name}\n{rpm} RPM    {bars}\nÚltimo minuto · Mín {min} · Media {avg} · Máx {max}"));
                        }
                        ["temp", name, t] => sensors.push(format!("{name}    {t} °C")),
                        _ => {}
                    }
                }
                if readings.is_empty() {
                    readings.push("Sin ventiladores detectados.".into())
                }
                text(fans, &readings.join("\n\n"));
                text(temps, &sensors.join("\n"));
                last = Some(Instant::now());
            }
            let action = ACTION.swap(0, Ordering::Relaxed);
            if action == 2 && session.is_some() {
                session.as_mut().unwrap().child.stdin.take();
            } else if action != 0 && supported && session.is_none() {
                let mode = if action == 2 {
                    "auto"
                } else if gtk_check_button_get_active(turbo) != 0 {
                    "turbo"
                } else {
                    "max"
                };
                match launch(mode) {
                    Ok(s) => {
                        session = Some(s);
                        text(status, "Esperando autorización de Ubuntu…");
                    }
                    Err(e) => text(status, &e.to_string()),
                }
            }
            if let Some(s) = session.as_mut() {
                for msg in s.messages.try_iter() {
                    text(status, &msg);
                }
                if let Ok(Some(code)) = s.child.try_wait() {
                    if !code.success() {
                        text(
                            status,
                            "El control terminó con un error o se canceló la autorización.",
                        );
                    }
                    for msg in s.messages.iter() {
                        text(status, &msg);
                    }
                    session = None;
                }
            }
            gtk_widget_set_sensitive(start, (supported && session.is_none()) as i32);
            gtk_widget_set_sensitive(turbo, session.is_none() as i32);
            gtk_widget_set_sensitive(auto, supported as i32);
            thread::sleep(Duration::from_millis(40));
        }
        if let Some(mut s) = session {
            s.child.stdin.take();
            let _ = s.child.wait();
        }
        ExitCode::SUCCESS
    }
}
