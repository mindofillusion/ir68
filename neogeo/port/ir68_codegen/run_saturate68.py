"""Vérification différentielle des objets des conversions sur le SSD de SER5."""
import json
from pathlib import Path
import random
import socket
import struct
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object
from saturate68 import FORMS


def limits(ty):
    bits = int(ty[1:])
    if ty[0] == "u":
        return 0, (1 << bits) - 1
    return -(1 << (bits - 1)), (1 << (bits - 1)) - 1


def cases(kind):
    lo, hi = limits(FORMS[kind][0])
    cuts = {lo, hi, lo+1, hi-1, 0, 1, -1, 127, 128, 254, 255, 256, 257,
            -32769, -32768, -32767, 32766, 32767, 32768, 65534, 65535, 65536}
    edge = sorted(i for i in cuts if lo <= i <= hi)
    rng = random.Random(68000)
    if "_to_" in kind:
        if hi - lo == 65535:
            for a in range(lo, hi + 1):
                yield a, 0
        else:
            for a in edge:
                yield a, 0
            for _ in range(4096):
                yield rng.randint(lo, hi), 0
    else:
        for a in edge:
            for b in edge:
                yield a, b
        for _ in range(8192):
            yield rng.randint(lo, hi), rng.randint(lo, hi)


def run(original, optimized):
    report = json.loads(optimized.with_suffix(".json").read_text())
    objects = [Object(path.read_bytes()) for path in (original, optimized)]
    total = 0
    for name, (_, output) in FORMS.items():
        low, high = limits(output)
        entry = report[name]
        assert entry["kind"] == "saturate-" + name and entry["after"] < entry["before"]
        for obj, size in zip(objects, ("before", "after")):
            code = bytes(obj.contents(obj.names.index(".text." + name)))
            assert len(code) == entry[size]
            cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
            cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
            cpu.mem_map(0, 0x10000)
            cpu.reg_write(SR, 0x2000)
            cpu.mem_write(0x1000, code)
            saved = {r: 0xaa000000 + r for r in [*range(A0+2, A0+7), *range(D0+2, D0+8)]}
            for r, value in saved.items():
                cpu.reg_write(r, value)
            for i, (a, b) in enumerate(cases(name), 1):
                exact = a+b if name.startswith("add") else a-b if name.startswith("sub") else a
                expected = max(low, min(exact, high)) & 0xffffffff
                stack = struct.pack(">III", 0x400, a & 0xffffffff, b & 0xffffffff)
                cpu.mem_write(0x8000, stack)
                cpu.reg_write(SP, 0x8000)
                cpu.reg_write(D0, 0xaaaaaaaa)
                cpu.emu_start(0x1000, 0x400, count=64)
                result = cpu.reg_read(D0)
                if result != expected:
                    raise AssertionError((name, size, a, b, hex(expected), hex(result)))
                assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
                assert cpu.mem_read(0x8000, len(stack)) == stack
                total += 1
            for r, value in saved.items():
                assert cpu.reg_read(r) == value
        print(name, i, flush=True)
    print(total, "appels MC68000 conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("Utiliser python3 -B run_saturate68.py sat.rust.o sat.o")
    run(*map(Path, sys.argv[1:]))
