import math
import subprocess
import sys
import threading

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Gdk, GLib, Graphene, Gtk

ENGINE = sys.argv[1]
CSS = b"""
window { background: #14242a; color: #edf7f5; }
.card { background: #20353b; border-radius: 14px; padding: 17px; }
.metric { font-size: 34px; font-weight: bold; color: #8de1cf; }
.heading { font-size: 23px; font-weight: bold; }
.caption { color: #b9d0cc; }
button, dropdown { border-radius: 8px; }
"""

def label(text="", style=None):
    widget = Gtk.Label(label=text, xalign=0)
    widget.set_wrap(True)
    if style:
        widget.add_css_class(style)
    return widget

def box(spacing=8, horizontal=False):
    return Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL if horizontal else Gtk.Orientation.VERTICAL, spacing=spacing)

def card():
    widget = box()
    widget.add_css_class("card")
    return widget

class HistoryGraph(Gtk.Widget):
    def __init__(self):
        super().__init__()
        self.series = []
        self.set_size_request(-1, 57)
        self.ink = Gdk.RGBA()
        self.ink.parse("#8de1cc")
        self.rule = Gdk.RGBA()
        self.rule.parse("#455f63")

    def do_snapshot(self, snapshot):
        width, height = self.get_width(), self.get_height()
        rect = Graphene.Rect()
        for y in (1, height / 2, height - 1):
            rect.init(0, y, width, 1)
            snapshot.append_color(self.rule, rect)
        ceiling = max(1000, math.ceil(max(self.series or [0]) / 1000) * 1000)
        step = width / 30
        for i, value in enumerate(self.series):
            h = max(1, (height - 2) * value / ceiling)
            rect.init(width - (len(self.series)-i)*step, height-h, max(1,step-2), h)
            snapshot.append_color(self.ink, rect)


class Dashboard:
    def __init__(self, app):
        self.window = Gtk.ApplicationWindow(application=app, title="Ventiladores")
        self.window.set_default_size(660, 735)
        theme = Gtk.CssProvider()
        theme.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), theme, 600)
        scroll = Gtk.ScrolledWindow()
        self.window.set_child(scroll)
        layout = box(12)
        for edge in ("top", "bottom", "start", "end"):
            getattr(layout, "set_margin_" + edge)(20)
        scroll.set_child(layout)
        layout.append(label("Ventiladores", "heading"))
        self.model = label("Leyendo el equipo…", "caption")
        layout.append(self.model)
        self.fans = box(8)
        layout.append(self.fans)
        self.widgets = {}
        self.no_fans = label("Sin lecturas de ventiladores disponibles.")
        self.fans.append(self.no_fans)
        self.no_fans.set_visible(False)

        control = card()
        layout.append(control)
        control.append(label("Control del ventilador ThinkPad", "heading"))
        row = box(6, True)
        self.profiles = Gtk.DropDown.new_from_strings(["Máximo normal · nivel 7", "Turbo · velocidad completa"])
        row.append(self.profiles)
        control.append(row)
        self.warning = label("Turbo puede superar la velocidad nominal del ventilador.", "caption")
        control.append(self.warning)
        self.warning.set_visible(False)
        self.profiles.connect("notify::selected", lambda w, _: self.warning.set_visible(w.get_selected() == 1))
        buttons = box(8, True)
        self.start = Gtk.Button(label="Iniciar sesión manual")
        self.auto = Gtk.Button(label="Volver a automático")
        self.start.connect("clicked", lambda *_: self.control(["max","turbo"][self.profiles.get_selected()]))
        self.auto.connect("clicked", self.automatic)
        buttons.append(self.start)
        buttons.append(self.auto)
        control.append(buttons)
        self.status = label("La lectura de sensores está activa.", "caption")
        control.append(self.status)
        self.thermals = card()
        layout.append(self.thermals)
        self.expander = Gtk.Expander(label="Sensores de temperatura")
        self.temps = label()
        self.expander.set_child(self.temps)
        self.thermals.append(self.expander)
        self.child = None
        self.supported = False
        self.closing = False
        self.stopping = False
        self.enabled()
        self.window.connect("close-request", self.close)
        self.monitor = subprocess.Popen([ENGINE,"monitor"], stdout=subprocess.PIPE, text=True)
        threading.Thread(target=self.read_monitor, daemon=True).start()
        self.window.present()

    def read_monitor(self):
        rows = []
        for line in self.monitor.stdout:
            if line.rstrip() == "fin":
                GLib.idle_add(self.update, rows)
                rows = []
            else:
                rows.append(line.rstrip("\n").split("\t"))
        GLib.idle_add(self.monitor_ended)

    def monitor_ended(self):
        if not self.closing:
            self.supported = False
            self.status.set_text("Se interrumpió la lectura de sensores. Vuelve a abrir la aplicación.")
            self.enabled()

    def enabled(self):
        idle = self.child is None
        self.start.set_sensitive(self.supported and idle)
        self.profiles.set_sensitive(idle)
        self.auto.set_sensitive((self.supported or not idle) and not self.stopping)

    def update(self, rows):
        if self.closing:
            return
        present, temps = set(), []
        for row in rows:
            if row[0] == "equipo":
                self.supported = row[3] == "true"
                self.model.set_text(f"{row[1]}   ·   Nivel actual: {row[2] or 'desconocido'}")
            elif row[0] == "fan":
                _, name, rpm, low, avg, high, history = row
                present.add(name)
                if name not in self.widgets:
                    panel = card()
                    panel.append(label(name.split(" [")[0], "caption"))
                    metric, stats = label(style="metric"), label(style="caption")
                    graph = HistoryGraph()
                    series = graph.series
                    for widget in (metric, graph, stats):
                        panel.append(widget)
                    self.fans.append(panel)
                    self.widgets[name] = panel, metric, graph, stats, series
                panel, metric, graph, stats, series = self.widgets[name]
                metric.set_text(f"{rpm} RPM")
                series[:] = [int(v) for v in history.split(",")]
                graph.queue_draw()
                stats.set_text(f"Último minuto (RPM)   ·   Mín {low}   ·   Media {avg}   ·   Máx {high}")
            elif row[0] == "temp":
                temps.append(f"{row[1].split(' [')[0]}    {row[2]} °C")
        for name in set(self.widgets) - present:
            self.fans.remove(self.widgets.pop(name)[0])
        self.no_fans.set_visible(not present)
        self.expander.set_label(f"Temperaturas   ·   {len(temps)} sensores")
        self.temps.set_text("\n".join(temps) or "Sin temperaturas disponibles.")
        if not self.supported and self.child is None:
            self.status.set_text("El controlador ThinkPad no ofrece control manual en este equipo.")
        self.enabled()

    def automatic(self, *_):
        if self.child is None:
            self.control("auto")
        else:
            self.release()
            self.status.set_text("Regresando a automático…")
            self.enabled()

    def release(self):
        self.stopping = True
        if self.child and self.child.stdin and not self.child.stdin.closed:
            self.child.stdin.close()

    def control(self, mode):
        if self.child:
            return
        self.child = subprocess.Popen([ENGINE,"control",mode,"0"], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        self.stopping = mode == "auto"
        self.enabled()
        self.status.set_text("Esperando autorización de Ubuntu…")
        threading.Thread(target=self.read_control, args=(self.child,), daemon=True).start()

    def read_control(self, child):
        lines = []
        for line in child.stdout:
            msg = line.strip()
            if msg == "Sesión manual activa.":
                GLib.idle_add(self.started)
            elif msg:
                lines.append(msg)
        code = child.wait()
        text = "\n".join(lines[-3:])
        if code in (126,127):
            text = "Ubuntu no concedió autorización. " + text
        elif code and not text:
            text = "El control terminó con un error."
        GLib.idle_add(self.finished, text)

    def started(self):
        if not self.stopping:
            self.status.set_text("Sesión manual activa sin límite de tiempo.")

    def finished(self, text):
        self.release()
        self.child = None
        self.stopping = False
        self.status.set_text(text)
        self.enabled()

    def close(self, *_):
        self.closing = True
        self.release()
        self.monitor.terminate()
        return False

app = Gtk.Application(application_id="local.thinkpad.Ventiladores")
def activate(app):
    if app.get_active_window():
        app.get_active_window().present()
    else:
        app.dashboard = Dashboard(app)
app.connect("activate", activate)
sys.exit(app.run([sys.argv[0]]))
