"""Exécuter des appels interbibliothèques de la scène et du banc, sur SER5."""
from collections import Counter
import json
import os
from pathlib import Path
import random
import re
import socket
import struct
import subprocess
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


MASK = 0xffffffff
SAVED = {r: 0xabcd0000 + r for r in [*range(D0+2, D0+8), *range(A0+2, A0+7)]}
STACK = 0x8000
OUT = 0x9002


def member(path):
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    files = subprocess.check_output([ar, "t", path], text=True).splitlines()
    name, = [f for f in files if f.endswith(".o")]
    return Object(subprocess.check_output([ar, "p", path, name]))


def refs(obj, ix):
    for i, s in enumerate(obj.sh):
        if s[7] != ix:
            continue
        assert s[1] != 9
        if s[1] == 4:
            for at, info, add in struct.iter_unpack(">IIi", obj.contents(i)):
                name = obj.syms[s[6]][info >> 8][0]
                yield at, info & 255, name, add


def machine(lib):
    obj = member(lib)
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x10000)
    entries = {}
    for method, address in (("6sprite10horizontal", 0x1000), ("6sprite6Sprite8position", 0x1400),
                            ("4view5Phase13write_between", 0x1c00), ("4view5Phase7between", 0x1800)):
        pattern = rf"\.text\._ZN7ir68_2d{method}17h[0-9a-f]+E"
        ix, = [i for i, label in enumerate(obj.names) if re.fullmatch(pattern, label)]
        code = obj.contents(ix)
        assert 0 < len(code) < 0x400
        for at, kind, name, add in refs(obj, ix):
            assert kind == 1 and not add
            # LIVE ne doit jamais appeler le multiplicateur. Le laisser hors mémoire.
            target = 0x500000 if name == "ir68_wide" else entries[name]
            struct.pack_into(">I", code, at, target)
        entries[obj.names[ix][6:]] = address
        cpu.mem_write(address, bytes(code))
    return cpu, entries


def reset(cpu, words):
    cpu.reg_write(SR, 0x2000)
    cpu.reg_write(SP, STACK)
    for reg, value in SAVED.items():
        cpu.reg_write(reg, value)
    cpu.mem_write(STACK, struct.pack(">"+"I"*len(words), *[n & MASK for n in words]))
    cpu.mem_write(OUT-2, b"\x75"*12)


def check(cpu, end, sp):
    assert cpu.reg_read(PC) == end and cpu.reg_read(SP) == sp
    assert all(cpu.reg_read(r) == value for r, value in SAVED.items())


def cases(cpu, entries, before, after):
    rng = random.Random(68000)
    fixed = [-2**31, -32769, -1, 0, 1, 32767, 65536, 2**31-1]
    samples = [(x,y) for x in fixed for y in fixed]
    samples.extend((rng.getrandbits(32), rng.getrandbits(32)) for _ in range(4096))
    original = Object(before.read_bytes())
    changed = Object(after.read_bytes())
    count = 0
    for index, name in enumerate(("sum", "pair", "array")):
        start = 0x2000 + index * 0x800
        for obj in (original, changed):
            ix = obj.names.index(".text.ir68_phase_"+name)
            code = obj.contents(ix)
            calls = list(refs(obj, ix))
            assert len(calls) == (2 if name == "pair" else 1)
            for at, kind, callee, add in calls:
                assert kind == 1 and not add and "5Phase7between" in callee
                assert code[at-2:at] == b"\x4e\xb9"
                assert (code[at+4:at+6] == b"\x59\x8f") == (obj is changed)
                struct.pack_into(">I", code, at, entries[callee])
            if obj is original:
                old_length = len(code)
                # Arrêter avant l'instruction qui suit le premier appel.
                # La pile se trouve quatre octets au-dessus du cadre réservé.
                assert code[:2] == b"\x9f\xfc"
                frame = int.from_bytes(code[2:6], "big")
                reset(cpu, [0x400] + ([OUT] if name == "array" else []) + [123, 456])
                cpu.mem_write(start, bytes(code))
                stop = start + calls[0][0] + 4
                cpu.emu_start(start, stop, count=512)
                assert cpu.reg_read(PC) == stop and cpu.reg_read(SP) == STACK-frame+4
                # Utiliser une adresse différente pour le cache de traduction.
                start += 0x400
            else:
                print(name, old_length, len(code), "octets")
                cpu.mem_write(start, bytes(code))
        for x, y in samples:
            reset(cpu, [0x400] + ([OUT] if name == "array" else []) + [x, y])
            cpu.emu_start(start, 0x400, count=768)
            check(cpu, 0x400, STACK + (8 if name == "array" else 4))
            if name == "array":
                assert cpu.reg_read(D0) == OUT
                expected = struct.pack(">HIIH", 0x7575, (y+1)&MASK, (x-1)&MASK, 0x7575)
                assert cpu.mem_read(OUT-2, 12) == expected
            else:
                assert cpu.reg_read(D0) == ((x+y if name == "sum" else y-x) & MASK)
            count += 1
    print(count, "appels du banc, quatre retours restaurés")


def sprites(cpu, entries, scene):
    """Extraire chaque paire JSR et SUBQ du code final de la scène."""
    obj = Object(scene.read_bytes())
    report = json.loads(scene.with_suffix(".sret.json").read_text())
    sites = 0
    seen = Counter()
    count = 0
    for ix, label in enumerate(obj.names):
        if not label.startswith(".text."):
            continue
        for at, kind, callee, add in refs(obj, ix):
            if obj.contents(ix)[at-2:at] == b"\x4e\xb9" and obj.contents(ix)[at+4:at+6] == b"\x59\x8f":
                seen[label[6:], callee] += 1
            if "6Sprite8position17" not in callee:
                continue
            assert kind == 1 and not add
            assert any(r["function"] == label[6:] and r["callee"] == callee
                       for r in report["restored"])
            code = obj.contents(ix)[at-2:at+6]
            assert code[:2] == b"\x4e\xb9" and code[6:] == b"\x59\x8f"
            struct.pack_into(">I", code, 2, entries[callee])
            start = 0x4000 + 16 * sites
            cpu.mem_write(start, bytes(code))
            sites += 1
            for cols, rows in [(1, 1), (2, 3), (16, 8), (21, 15)]:
                # Champs de Sprite dans la rlib 1.85.1, largeur puis hauteur.
                cpu.mem_write(0xa00a, struct.pack(">HB", cols, rows))
                for x in [-32768, *range(-350, 339), 32767]:
                    for y in [-32768, -16*rows, 1-16*rows, 0, 223, 224, 32767]:
                        reset(cpu, [OUT, 0xa000, x, y])
                        cpu.emu_start(start, start+8, count=512)
                        check(cpu, start+8, STACK)
                        first = min(cols, max(0, -x)//16)
                        end = min(cols, max(0, 335-x)//16)
                        result = (0, 0, 0, 0)
                        if first < end and -16*rows < y < 224:
                            result = (x, ((496-y)<<7 | rows)&65535, first, end)
                        expected = struct.pack(">HhHHHH", 0x7575, *result, 0x7575)
                        assert cpu.mem_read(OUT-2, 12) == expected, (x, y, cols, rows)
                        count += 1
    assert seen == Counter((r["function"], r["callee"]) for r in report["restored"])
    assert sites == 3
    print(count, "positions de sprites sur", sites, "sites de scene26")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 5:
        sys.exit("python3 -B run_sret68.py libir68_2d.rlib avant.o apres.o scene.o")
    lib, before, after, scene = map(Path, sys.argv[1:])
    cpu, entries = machine(lib)
    cases(cpu, entries, before, after)
    sprites(cpu, entries, scene)
