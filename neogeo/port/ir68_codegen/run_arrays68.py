"""Sur SER5, comparer les objets de bench_arrays68.rs à un calcul indépendant."""
import json
import random
import socket
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)

from object51 import Object


def words(values):
    return struct.pack(f">{len(values)}H", *values)


def execute(code, args, data, result=None):
    """Contrôler le retour, les registres préservés et la mémoire avec sentinelles."""
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x40000)
    cpu.mem_write(0x1000, code)
    cpu.reg_write(SR, 0x2000)
    saved = {}
    for base, n in ((A0, 7), (D0, 8)):
        for i in range(n):
            reg = base + i
            seed = 0xa5a5ff00 + reg
            cpu.reg_write(reg, seed)
            if i >= 2:
                saved[reg] = seed
    stack = struct.pack(f">{len(args) + 1}I", 0x400, *args)
    cpu.mem_write(0x8000, stack)
    cpu.reg_write(SP, 0x8000)
    pad = b"\x5a\xa5" * 8
    for pos, before, _ in data:
        cpu.mem_write(pos - len(pad), pad + before + pad)
    cpu.emu_start(0x1000, 0x400, count=100 + 16 * max(len(b) for _, b, _ in data))
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
    assert cpu.mem_read(0x8000, len(stack)) == stack
    for reg, expected in saved.items():
        assert cpu.reg_read(reg) == expected, reg
    for pos, _, after in data:
        expected = pad + after + pad
        assert cpu.mem_read(pos - len(pad), len(expected)) == expected, hex(pos)
    if result is not None:
        assert cpu.reg_read(D0) == result


def section(obj, name):
    return bytes(obj.contents(obj.names.index(".text." + name)))


def run(original, dbra, subq):
    names = ("row_offset", "row_sum", "row_expand")
    objs = [Object(p.read_bytes()) for p in (original, dbra, subq)]
    for path, obj, mode in zip((dbra, subq), objs[1:], ("dbra", "subq-bne")):
        report = json.loads(path.with_suffix(".json").read_text())
        for name in names:
            record = report[name]
            assert record["counter"] == mode and record["kind"] == name.replace("row_", "array-")
            assert len(section(objs[0], name)) == record["before"]
            assert len(section(obj, name)) == record["after"] < record["before"]
    rng = random.Random(68000)
    x, lut, dst = 0x10001, 0x11000, 0x12000
    for n in range(32):
        row = [rng.randrange(65536) for _ in range(128)]
        row[:5] = [0, 1, 0x7fff, 0x8000, 0xffff]
        bias = row[n] if n < 5 else rng.randrange(65536)
        table = [(i * 257 + n) & 65535 for i in range(256)]
        indices = bytes(range(256)) if n == 0 else bytes([255, 0, 128, 127] * 64)
        if n > 1:
            indices = rng.randbytes(256)
        for obj in objs:
            execute(section(obj, "row_offset"), [dst, bias],
                    [(dst, words(row), words([(v + bias) & 65535 for v in row]))])
            execute(section(obj, "row_sum"), [dst],
                    [(dst, words(row[:64]), words(row[:64]))], sum(row[:64]) & 65535)
            execute(section(obj, "row_expand"), [x, lut, dst],
                    [(x, indices, indices), (lut, words(table), words(table)),
                     (dst, b"\xcc" * 512, words([table[i] for i in indices]))])
    print("288 exécutions MC68000 conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 4:
        sys.exit("Utiliser python3 -B run_arrays68.py reference.o dbra.o subq.o")
    run(*map(Path, sys.argv[1:]))
