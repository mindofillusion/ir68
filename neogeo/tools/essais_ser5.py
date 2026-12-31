"""Banc rapide à exécuter sous verrou dans une copie temporaire sur SER5."""
import os
import re
import socket
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CODEGEN = ROOT / "port/ir68_codegen"


def rust():
    total = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
        with tarfile.open(ROOT / "build/rust-ser5.tar.xz") as pack:
            for entry in pack:
                if not entry.isfile() or not re.fullmatch(r"[a-zA-Z0-9_]+", entry.name):
                    raise ValueError(entry.name)
                pack.extract(entry, path=tmp, filter="data")
        binaries = sorted(Path(tmp).iterdir())
        if not binaries:
            raise RuntimeError("Archive vide")
        for binary in binaries:
            result = subprocess.run([binary, "--test-threads=2", "--quiet"], cwd=ROOT,
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                    text=True, timeout=180)
            match = re.search(r"test result: ok\. (\d+) passed", result.stdout)
            if result.returncode or not match:
                raise RuntimeError(f"{binary.name}\n{result.stdout}")
            total += int(match[1])
            print(binary.name, result.stdout.split("test result: ")[-1].strip())
        print(f"Rust, {len(binaries)} exécutables, {total} tests réussis", flush=True)


def compiler():
    sys.path[:0] = [str(CODEGEN), str(ROOT / "console")]
    sys.path[:0] = [str(ROOT / "port"), str(ROOT / "port/ir68_fps/tools")]
    # Garder les suites qui exigent des objets préparés ou le kit différentiel à part.
    names = (
        "determinant68 threshold strip_dispatch68 plane_uv68 address68 products68 "
        "lekktor68 literal_tables raytree68 returns68 scb_pairs68 scene_2d "
        "selects stack_records stack_stores stack_words arrays68 branches68 elf68 packneo masks68 "
        "saturate68 compact68 mask_select68 truth68 solid68 fixture motion68 ease68 audit68 sret68 display_words word_btst vram68"
    )
    suite = unittest.defaultTestLoader.loadTestsFromNames(["test_" + n for n in names.split()])
    suite.addTests(unittest.defaultTestLoader.loadTestsFromName("ir68_audio.test_audio"))
    result = unittest.TextTestRunner().run(suite)
    if not result.wasSuccessful():
        raise SystemExit(1)


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in ROOT.parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    rust()
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
        with tarfile.open(ROOT / "build/scene-ser5.tar.gz") as pack:
            for name in ("scene26.ll", "scene26.s"):
                member = pack.getmember(name)
                if not member.isfile():
                    raise ValueError(name)
                pack.extract(member, tmp, filter="data")
        os.chdir(tmp)
        try:
            compiler()
        finally:
            os.chdir(ROOT)
