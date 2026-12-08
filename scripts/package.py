"""Construye el paquete desde la raíz del proyecto con python3 scripts/package.py."""
import subprocess
import sys
import tempfile
import shutil
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
if len(sys.argv) == 1:
    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=root, check=True)
binary = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target/release/ventiladores"
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
arch = subprocess.check_output(["dpkg", "--print-architecture"], text=True).strip()
with tempfile.TemporaryDirectory() as tmp:
    stage = Path(tmp)
    for src, dest in [(binary, "usr/bin/ventiladores"), (root / "local.thinkpad.Ventiladores.desktop", "usr/share/applications/local.thinkpad.Ventiladores.desktop")]:
        path = stage / dest
        path.parent.mkdir(parents=True)
        shutil.copy2(src, path)
    (stage / "DEBIAN").mkdir()
    (stage / "DEBIAN/control").write_text(f"""Package: ventiladores-thinkpad
Version: {version}
Architecture: {arch}
Maintainer: Will <will@users.noreply.github.com>
Depends: libc6, libgcc-s1, python3-gi, gir1.2-gtk-4.0, gir1.2-graphene-1.0, pkexec, systemd, util-linux, bash
Suggests: thinkfan
Description: Monitor de temperaturas y control del ventilador ThinkPad
""")
    dist = root / "dist"
    dist.mkdir(exist_ok=True)
    subprocess.run(["dpkg-deb", "--build", "--root-owner-group", stage, dist / f"ventiladores-thinkpad_{version}_{arch}.deb"], check=True)
