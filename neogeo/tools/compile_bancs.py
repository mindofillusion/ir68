"""Compile les bancs Rust sous Linux x86_64 sans les lancer."""
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PORT = ROOT / "port"
CRATES = "audio68 pad68 ir68_3d ir68_portal ir68_fps ir68_2d ir68_beam ir68_checkpoint ir68_guide ir68_motion ir68_race ir68_traffic ir68_tube ir68_arcade".split()
DEPS = {"ir68_fps": ["ir68_3d"], "ir68_2d": CRATES[:5]}


def build(tmp):
    bins = []
    for name in CRATES:
        base = PORT / name
        src = base / "lib.rs"
        if not src.exists():
            src = base / "src/lib.rs"
        args = [os.getenv("RUSTC", "rustc"), "--edition=2021", "-C", "strip=symbols",
                "-L", f"dependency={tmp}"]
        for dep in DEPS.get(name, []):
            args += ["--extern", f"{dep}={tmp}/lib{dep}.rlib"]
        if name in CRATES[:6]:
            subprocess.run([*args, "--crate-name", name, "--crate-type=rlib", src,
                            "-o", tmp / f"lib{name}.rlib"], check=True)
        for test in [src, *sorted((base / "tests").glob("*.rs"))]:
            target = name if test == src else f"{name}_{test.stem}"
            extra = [] if test == src else ["--extern", f"{name}={tmp}/lib{name}.rlib"]
            dest = tmp / target
            subprocess.run([*args, *extra, "--test", "--crate-name", target, test,
                            "-o", dest], check=True)
            bins.append(dest)
    return bins


if __name__ == "__main__":
    out = ROOT / "build"
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as work:
        paths = build(Path(work))
        archive = Path(work) / "rust-ser5.tar.xz"
        with tarfile.open(archive, "w:xz", preset=3) as tar:
            for path in paths:
                tar.add(path, arcname=path.name)
        archive.replace(out / archive.name)
        print(f"{len(paths)} exécutables dans build/{archive.name}")
