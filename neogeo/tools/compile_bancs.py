"""Compile les bancs Rust sous Linux x86_64 sans les lancer."""
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PORT = ROOT / "port"
CRATES = "audio68 pad68 ir68_3d ir68_portal ir68_fps ir68_2d ir68_beam ir68_checkpoint ir68_guide ir68_motion ir68_race ir68_traffic ir68_tube ir68_arcade".split()
DEPS = {"ir68_fps": ["ir68_3d"], "ir68_2d": CRATES[:5]}


sys.path.insert(0, str(PORT / "ir68_codegen"))


def build_lekktor(tmp):
    # Même source, deux domaines de sélecteurs et deux modes de collecte.
    from lekktor68 import configure
    table = tmp / "dispatch.bin"
    table.write_bytes(bytes((1, 3, 1)))
    profile = tmp / "counts.bin"
    profile.write_bytes(bytes(4) + (2).to_bytes(4, "big") + bytes(254 * 4))
    for closed in (False, True):
        for record in (False, True):
            flags, inc, _ = configure(table if closed else None,
                                      None if record else profile, record, tmp)
            target = "lekktor_" + ("closed" if closed else "open")
            if record:
                target += "_record"
            dest = tmp / target
            subprocess.run([os.getenv("RUSTC", "rustc"), "--edition=2021", "-C", "strip=symbols",
                            "--test", "--crate-name", target, *flags,
                            PORT / "ir68_codegen/examples/lekktor.rs", "-o", dest],
                           env=dict(os.environ, IR68_LEKKTOR=inc), check=True)
            yield dest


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
    bins.extend(build_lekktor(tmp))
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
