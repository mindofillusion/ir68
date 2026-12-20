"""Standalone Rust/LLVM to 68000 exporter for the supported IR68 18 subset.
Use the register contracts recorded in the manifest.
"""

from pathlib import Path
import argparse, os, re, sys, json, subprocess, hashlib, shutil
import ir18 as ir
import llvmlite.binding as llvm

assert __debug__


def source(path, output):
    if path.suffix == ".ll":
        return path
    if path.suffix != ".rs":
        raise ValueError("Expected a no_std Rust file or m68k LLVM IR")
    root = output / "crate"
    root.mkdir(exist_ok=True, parents=True)
    (root / "Cargo.toml").write_text("""[package]
name = "ir68_input"
version = "0.1.0"
edition = "2021"
[workspace]
[lib]
path = "lib.rs"
[profile.release]
panic = "abort"
codegen-units = 1
""")
    shutil.copyfile(path, root / "lib.rs")
    subprocess.run(
        [
            "cargo",
            "rustc",
            "--offline",
            "--target-dir",
            "target",
            "-Zbuild-std=core",
            "--release",
            "--lib",
            "--target",
            "m68k-unknown-none-elf",
            "--",
            "-Ctarget-cpu=M68000",
            "-Copt-level=3",
            "-Cllvm-args=-unroll-threshold=0",
            "--emit=llvm-ir",
        ],
        cwd=root,
        check=True,
    )
    return max(
        (root / "target").rglob("ir68_input-*.ll"), key=lambda p: p.stat().st_mtime_ns
    )


def prefer_fit(sample):
    """Peeling saves 18 cycles for a first-line hit and costs 2 otherwise."""
    if not isinstance(sample, dict) or set(sample) != {"immediate", "trials"}:
        raise ValueError("Expected immediate and trials for each profiled symbol")
    n, k = sample["trials"], sample["immediate"]
    if type(n) != int or type(k) != int or not 0 <= k <= n or n < 1:
        raise ValueError("Bad sample counts")
    return "speed" if k * 10 > n else "size"


def detect(f, profile="speed", flags="word"):
    signature = [str(i.type) for i in f.arguments]
    assert str(f.global_value_type.get_function_return()) == "i16"
    assert not f.global_value_type.is_function_vararg
    regs = "d0"
    if signature == ["i16"]:
        seq = ir.snap(f)
        op = "snap"
        inputs = "d0.w"
        scratch = []
    elif signature == ["i16"] * 4:
        seq = ir.mask(f)
        op = "lanes"
        inputs = "d2.w,d5.w,d6.w,d4.w"
        scratch = ["d2", "d3"]
        regs = "d4"
        if flags == "word":
            scratch += ["d7"]
            seq = ["subx.w d7,d7"] + seq[:-1] + ["add.w d7,d7", "tst.w d4", "rts"]
    elif signature == ["i16"] * 2:
        spec = ir.product(f)
        op = "signed" if spec.signed else "unsigned"
        op += "_shift_" + str(spec.fractional)
        inputs = "d0.w,d1.w"
        scratch = []
        seq = spec.emit() + (["tst.w d0"] if flags == "word" else []) + ["rts"]
    elif signature == ["ptr", "i16"]:
        inputs = "a0,d1.w"
        scratch = ["a0", "a1"]
        # Check both layouts by graph. A name alone never selects a kernel.
        try:
            n = ir.search_spec(f, True)
        except (ValueError, TypeError, AssertionError, IndexError):
            n = ir.search_spec(f, False)
            seq = ir.search(f)
            scratch += ["d2"]
            op = "gap_" + str(n)
        else:
            if n == 1:
                profile = "size"
            seq = ir.fit(f, profile)
            op = "fit_" + str(n)
    else:
        raise ValueError("Unsupported ABI")
    info = dict(
        pattern=op,
        arguments=inputs,
        result=regs + ".w",
        scratch=scratch,
        ccr="X preserved, NZ from result.w, VC zero" if flags == "word" else "native",
    )
    if op.startswith("fit_"):
        info["layout"] = profile
    return seq, info


def emit(
    path, out, entries=(), profile="speed", flags="word", assemble=True, weights=None, detector=detect
):
    if weights is None:
        weights = {}
    if not isinstance(weights, dict) or (weights and profile != "auto"):
        raise ValueError("Pass symbol samples with --profile auto")
    layouts = {name: prefer_fit(sample) for name, sample in weights.items()}
    out.mkdir(exist_ok=True, parents=True)
    ll = source(path, out)
    text = ll.read_text(encoding="utf-8-sig")
    m = llvm.parse_assembly(text.replace(", target_mem: none", ""))
    m.verify()
    if m.triple != "m68k" or not str(m.data_layout).startswith("E-"):
        raise ValueError("Expected big-endian m68k LLVM IR")
    manifest = dict(
        source=hashlib.sha256(path.read_bytes()).hexdigest(),
        profile=profile,
        flags=flags,
        functions={},
        skipped=[],
    )
    commands = []
    for f in m.functions:
        name = f.name
        if f.is_declaration or (entries and name not in entries):
            continue
        if not re.fullmatch("[a-zA-Z_][a-zA-Z0-9_]*", name):
            manifest["skipped"].append(name)
            continue
        layout = layouts.get(name, "speed") if profile == "auto" else profile
        try:
            seq, info = detector(f, layout, flags)
        except (AssertionError, ValueError, TypeError, IndexError, KeyError):
            manifest["skipped"].append(name)
            continue
        prefix = "ir68_" + name
        symbol = prefix + ":"
        labels = {l[:-1] for l in seq if l.endswith(":")}
        for label in sorted(labels, key=len, reverse=True):
            seq = [
                re.sub(r"\b" + label + r"\b", prefix + "__" + label, line)
                for line in seq
            ]
        if any(other.lower() == name.lower() for other in manifest["functions"]):
            raise ValueError("Ambiguous symbol on case-insensitive filesystems")
        commands.append((prefix, symbol, seq, info))
        manifest["functions"][name] = info
    for name in layouts:
        if "layout" not in manifest["functions"].get(name, {}):
            raise ValueError("Not a selected fit loop: " + name)
        manifest["functions"][name]["sample"] = weights[name]
    missing = set(entries) - set(manifest["functions"])
    if missing:
        raise ValueError(
            "Unsupported or absent functions: " + ", ".join(sorted(missing))
        )
    if not commands:
        raise ValueError("No matching functions")
    blobs = []
    for prefix, symbol, seq, info in commands:
        asm = out / (prefix + ".s")
        code = (
            symbol
            + "\n"
            + "".join(("" if l.endswith(":") else " ") + l + "\n" for l in seq)
        )
        asm.write_text(code, encoding="ascii")
        blobs.append(code)
        if assemble:
            image = out / (prefix + ".bin")
            subprocess.run(
                [
                    os.environ["VASM"],
                    "-m68000",
                    "-quiet",
                    "-no-opt",
                    "-Fbin",
                    "-o",
                    str(image),
                    str(asm),
                ],
                check=True,
            )
            data = image.read_bytes()
            info.update(bytes=len(data), sha=hashlib.sha256(data).hexdigest())
    (out / "routines.inc").write_text("\n".join(blobs), encoding="ascii")
    (out / "abi.json").write_text(json.dumps(manifest, indent=2))
    return manifest


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("input", type=Path)
    cli.add_argument("--out", type=Path, default=Path("build/export"))
    cli.add_argument("--entry", action="append", default=[])
    cli.add_argument("--profile", choices=["speed", "size", "auto"], default="speed")
    cli.add_argument("--weights", type=Path)
    cli.add_argument("--flags", choices=["word", "native"], default="word")
    cli.add_argument("--asm-only", action="store_true")
    a = cli.parse_args()
    result = emit(
        a.input,
        a.out,
        a.entry,
        a.profile,
        a.flags,
        not a.asm_only,
        json.loads(a.weights.read_bytes()) if a.weights else None,
    )
    for name, info in result["functions"].items():
        print(name, info["pattern"], info.get("bytes", ""))
    print("Non reconnus", len(result["skipped"]))
