# Ventiladores ThinkPad

Monitor de escritorio para Ubuntu con motor en Rust e interfaz GTK4 en Python. Muestra las RPM, el mínimo, la media y el máximo del último minuto, además de las temperaturas de los sensores Linux. Probado en ThinkPad T14s Gen 2i con Ubuntu 26.04 amd64.

## Instalar

Desde la carpeta del paquete ejecuta `sudo apt install ./ventiladores-thinkpad_0.1.0_amd64.deb`. Abre **Ventiladores** en el menú o ejecuta `ventiladores diagnostico` para consultar los sensores en la terminal.

## Control manual

Para cambiar la velocidad se requiere un ThinkPad compatible con thinkpad_acpi, el parámetro fan_control habilitado y el servicio Thinkfan configurado y activo. Selecciona **Máximo normal** (nivel 7) o **Turbo** (full-speed) y autoriza la operación. Turbo puede superar la velocidad nominal del ventilador. La sesión dura hasta que pulses **Volver a automático** o cierres la ventana. La aplicación intenta restaurar Thinkfan y comprueba su estado.

## Compilar

Desde la raíz del repositorio, con Rust estable, Cargo, Python 3.11 o posterior y dpkg instalados, ejecuta:

```sh
cargo build --release --locked
python3 scripts/package.py
```

El paquete queda en `dist/`. El código del motor, la interfaz y el controlador está en `src/`.
