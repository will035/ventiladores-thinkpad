// Ejecutar desde la raíz del repositorio.
use std::{env, fs, io, path::Path, process::Command};
fn main() -> io::Result<()> {
    let binary = env::args()
        .nth(1)
        .unwrap_or_else(|| "target/release/ventiladores".into());
    let version = env!("CARGO_PKG_VERSION");
    let arch = Command::new("dpkg").arg("--print-architecture").output()?;
    if !arch.status.success() {
        return Err(io::Error::other("dpkg falló"));
    }
    let arch = String::from_utf8_lossy(&arch.stdout);
    let arch = arch.trim();
    fs::create_dir_all("dist")?;
    let stage = Path::new("dist").join(format!("stage-{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        for dir in ["DEBIAN", "usr/bin", "usr/share/applications"] {
            fs::create_dir_all(stage.join(dir))?;
        }
        fs::copy(binary, stage.join("usr/bin/ventiladores"))?;
        let launcher = "local.thinkpad.Ventiladores.desktop";
        fs::copy(
            launcher,
            stage.join("usr/share/applications").join(launcher),
        )?;
        fs::write(stage.join("DEBIAN/control"),format!("Package: ventiladores-thinkpad\nVersion: {version}\nArchitecture: {arch}\nMaintainer: Will <will@users.noreply.github.com>\nDepends: libc6, libgcc-s1, libgtk-4-1, libglib2.0-0t64, pkexec, systemd\nSuggests: thinkfan\nDescription: Monitor de temperaturas y control del ventilador ThinkPad\n"))?;
        let ok = Command::new("dpkg-deb")
            .args(["--build", "--root-owner-group"])
            .arg(&stage)
            .arg(format!("dist/ventiladores-thinkpad_{version}_{arch}.deb"))
            .status()?
            .success();
        if ok {
            Ok(())
        } else {
            Err(io::Error::other("No se pudo crear el paquete"))
        }
    })();
    fs::remove_dir_all(stage)?;
    result
}
