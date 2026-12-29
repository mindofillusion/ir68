"""Banc différentiel des sept fonctions, dans une copie temporaire sur SER5."""
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)

from object51 import Object

# Un appel C par mot. Le second argument, ignoré par les fonctions
# unaires, est placé sur la pile avant le premier. Enregistrer D0 entier.
DRIVER = """
    moveq #-1,d2
again:
    move.l (a3)+,-(sp)
    move.l (a3)+,-(sp)
    moveq #-1,d0
    moveq #-1,d1
    bsr.w tested
    addq.l #8,sp
    move.l d0,(a2)+
    dbra d2,again
    rts
tested:
"""
N = 65536
OPS = {
    "first": lambda x, y: (x & -x).bit_length() - 1 if x else 16,
    "leading": lambda x, y: 16 - x.bit_length(),
    "count": lambda x, y: x.bit_count(),
    "lowest": lambda x, y: x & -x,
    "without_lowest": lambda x, y: x & (x - 1),
    "distance": lambda x, y: (x ^ y).bit_count(),
    "added": lambda x, y: y & ~x,
}


def driver():
    with tempfile.TemporaryDirectory(dir=Path.cwd()) as tmp:
        src = Path(tmp) / "driver.s"
        out = src.with_suffix(".bin")
        src.write_text(DRIVER)
        subprocess.run([os.environ["IR68_VASM"], "-quiet", "-m68000", "-no-opt",
                        "-Fbin", "-o", out, src], check=True)
        return out.read_bytes()


def execute(binary, data):
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x100000)
    cpu.mem_write(0x1000, binary)
    cpu.reg_write(SR, 0x2000)
    cpu.reg_write(SP, 0x8000)
    cpu.mem_write(0x8000, struct.pack(">I", 0x400))
    src, dst = 0x10000, 0xa0000
    cpu.mem_write(src, data)
    cpu.reg_write(A0 + 2, dst)
    cpu.reg_write(A0 + 3, src)
    guard = b"\x55\xaa" * 8
    cpu.mem_write(dst - len(guard), guard)
    cpu.mem_write(dst + 4*N, guard)
    saved = {reg: 0xb0000000 + reg for reg in [*range(D0+3, D0+8), *range(A0+4, A0+7)]}
    for reg, value in saved.items():
        cpu.reg_write(reg, value)
    cpu.emu_start(0x1000, 0x400, timeout=15_000_000)
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
    assert cpu.reg_read(A0 + 2) == dst + 4*N and cpu.reg_read(A0 + 3) == src + 8*N
    assert cpu.reg_read(D0 + 2) == 0xffffffff
    for reg, value in saved.items():
        assert cpu.reg_read(reg) == value, reg
    assert cpu.mem_read(src, len(data)) == data
    assert cpu.mem_read(dst - len(guard), len(guard)) == guard
    assert cpu.mem_read(dst + 4*N, len(guard)) == guard
    return cpu.mem_read(dst, 4*N)


def run(original, optimized):
    prefix = driver()
    report = json.loads(optimized.with_suffix(".json").read_text())
    objects = [Object(p.read_bytes()) for p in (original, optimized)]
    total = 0
    for name, operation in OPS.items():
        info = report[name]
        assert info["kind"] == "mask-" + name.replace("_", "-")
        blocks = [bytes(o.contents(o.names.index(".text." + name))) for o in objects]
        assert list(map(len, blocks)) == [info["before"], info["after"]]
        assert len(blocks[1]) < len(blocks[0])
        patterns = [lambda x: 0x5aa5]
        if name in ("distance", "added"):
            patterns += [lambda x: 0, lambda x: 65535, lambda x: x,
                         lambda x: x ^ 65535, lambda x: (25173*x + 13849) & 65535]
        for pattern in patterns:
            data = b"".join(struct.pack(">II", pattern(x), x) for x in range(N))
            expected = b"".join(struct.pack(">I", operation(x, pattern(x))) for x in range(N))
            for path, block in zip((original, optimized), blocks):
                result = execute(prefix + block, data)
                if result != expected:
                    i = next(i for i, (a, b) in enumerate(zip(result, expected)) if a != b) // 4
                    raise AssertionError((path, name, i, pattern(i), result[4*i:4*i+4].hex(),
                                          expected[4*i:4*i+4].hex()))
                total += N
        print(name, len(blocks[0]), len(blocks[1]), len(patterns) * N, flush=True)
    print(total, "appels MC68000 conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("Utiliser python3 -B run_masks68.py masks.rust.o masks.o")
    run(*map(Path, sys.argv[1:]))
