"""Essais de séquences et de deux routines de scene26 sur le SSD de SER5."""
import os
from pathlib import Path
import re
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

from compact68 import rewrite, audit
from object51 import Object


def cpu_for(code):
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x40000)
    cpu.mem_write(0x1000, code)
    return cpu


def fragments():
    for op in ("adda", "suba"):
        for n in (-32767, -16, -8, -1, 1, 4, 8, 9, 20, 32767):
            yield f"{op}.l #{n},%sp"
    for width in "bwl":
        test = f"cmpi.{width} #0,%d0"
        yield test
        for op in ("move", "or", "and", "eor"):
            yield f"{op}.{width} %d1,%d0\n{test}"
    for width, mask in (("b", 255), ("w", 65535)):
        for src in ("%d1", "(4,%sp)", "(%sp)"):
            yield f"move.{width} {src},%d0\nand.l #{mask},%d0"
        yield f"move.l %d1,%d0\nand.l #{mask},%d0"
    yield "move.l %a0,%d0\nand.l #65535,%d0"


def assemble(text):
    with tempfile.TemporaryDirectory(dir=Path.cwd()) as temp:
        src = Path(temp) / "fragments.s"
        out = src.with_suffix(".o")
        src.write_text(text)
        subprocess.run([os.environ.get("IR68_AS", "m68k-linux-gnu-as"),
                        "-m68000", "-o", out, src], check=True)
        return Object(out.read_bytes())


def execute(cpu, length, value, flags):
    cpu.reg_write(SR, 0x2000 | flags)
    cpu.reg_write(SP, 0x18000)
    cpu.reg_write(D0, value)
    cpu.reg_write(D0+1, value ^ 0x5555aaaa)
    cpu.reg_write(A0, value)
    data = struct.pack(">II", value, value ^ 0xaaaaaaaa)
    cpu.mem_write(0x18000, data)
    cpu.emu_start(0x1000, 0x1000+length, count=16)
    assert cpu.reg_read(PC) == 0x1000+length
    assert cpu.mem_read(0x18000, len(data)) == data
    # MOVE SR en fin de séquence matérialise les cinq bits différés du CCR.
    ccr = int.from_bytes(cpu.mem_read(0x3000, 2), "big") & 31
    return ccr, *(cpu.reg_read(reg) for reg in (D0, D0+1, A0, SP))


def check_fragments():
    cases = list(fragments())
    source = "".join(f'.section .text.c{i},"ax",@progbits\n{code}\n'
                     'move.w %sr,0x3000\n' for i, code in enumerate(cases))
    candidate, counts = rewrite(source)
    assert sum(counts.values()) == len(cases)
    old, new = assemble(source), assemble(candidate)
    n = 0
    values = (0, 1, 127, 128, 255, 256, 32767, 32768, 65535, 65536,
              0x7fffffff, 0x80000000, 0xffffffff, 0xdeadbeef)
    for i, code in enumerate(cases):
        blocks = [bytes(o.contents(o.names.index(f".text.c{i}"))) for o in (old, new)]
        assert len(blocks[1]) < len(blocks[0]), code
        cpus = [cpu_for(block) for block in blocks]
        for x in values:
            for flags in range(32):
                a, b = [execute(cpu, len(block), x, flags) for cpu, block in zip(cpus, blocks)]
                assert a == b, (code, x, flags, a, b)
                if "%sp" in code and code.startswith(("adda", "suba")):
                    assert a[0] == flags, (code, flags, a)
                n += 1
    print(len(cases), "séquences,", n, "comparaisons des registres et du CCR")


def function(obj, pattern):
    index, = [i for i, name in enumerate(obj.names) if re.fullmatch(pattern, name)]
    assert not any(s[1] in (4, 9) and s[7] == index for s in obj.sh)
    return cpu_for(bytes(obj.contents(index)))


def call(cpu, *args, x=0):
    stack = struct.pack(">" + "I"*(len(args)+1), 0x400, *args)
    cpu.reg_write(SR, 0x2000 | (x << 4))
    cpu.reg_write(SP, 0x8000)
    cpu.reg_write(D0+2, 0x1234fedc)
    cpu.reg_write(D0+3, 0x76543210)
    cpu.mem_write(0x8000, stack)
    cpu.emu_start(0x1000, 0x400, count=100000)
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
    assert cpu.reg_read(D0+2) == 0x1234fedc and cpu.mem_read(0x8000, len(stack)) == stack
    assert cpu.reg_read(D0+3) == 0x76543210
    return cpu.reg_read(D0)


def scene(before, after):
    old, new = (Object(Path(p).read_bytes()) for p in (before, after))
    print(audit(old, new))
    ir = Path(before).with_suffix("").with_suffix(".ll").read_text()
    names = re.findall(r'^define [^@\n]+@"([^"]*SpecArrayEq[^"]*7spec_eq17h[0-9a-f]+E)"'
                       r'\([^)\n]*dereferenceable\(8\) %a, [^\n]*dereferenceable\(8\) %b\)', ir, re.M)
    name, = names
    for obj in (old, new):
        fill = function(obj, r"\.text\._ZN4core5slice.*4fill17h[0-9a-f]+E")
        for size in (0, 1, 2, 7, 16, 255, 1024):
            for value in (0, 1, 0x7fff, 0x8000, 0xffff):
                pad = b"\x5a\xa5" * 8
                fill.mem_write(0x10000-len(pad), pad + b"\x55"*(2*size) + pad)
                call(fill, 0x10000, size, value)
                expected = pad + struct.pack(">H", value)*size + pad
                assert fill.mem_read(0x10000-len(pad), len(expected)) == expected
        # Cette instanciation de scene26 compare deux tableaux de huit octets.
        eq = function(obj, re.escape(".text." + name))
        for i in range(65):
            first = 0x0123456789abcdef
            second = first if i == 64 else first ^ (1 << i)
            data = struct.pack(">QQ", first, second)
            eq.mem_write(0x10000, data)
            result = call(eq, 0x10000, 0x10008)
            # SEQ puis AND.L #255 dans les deux objets de rustc 1.85.1.
            # Vérifier la représentation observée, y compris les bits hauts.
            assert result == (255 if i == 64 else 0), (i, result)
            assert eq.mem_read(0x10000, 16) == data
    print("200 appels de scene26 conformes")


def tiles(before, after):
    for path in (before, after):
        obj = Object(Path(path).read_bytes())
        number = function(obj, r"\.text\.tile_number")
        recolor = function(obj, r"\.text\.recolor")
        for flags in range(65536):
            lo = (flags * 31337 + 0x1234) & 65535
            pair = (lo << 16) | flags
            palette, mirrors = (flags ^ 0x5a) & 255, (flags >> 8) & 3
            valid = flags & 0x8c == 0
            expected = lo + ((flags >> 4) & 7)*65536 if valid else 0xffffffff
            for x in (0, 1):
                assert call(number, pair, x=x) == expected, (path, pair, x)
            updated = ((lo << 16) | (palette << 8) | (flags & 0x70) | mirrors)
            assert call(recolor, pair, palette, mirrors) == (updated if valid else 0xffffffff)
    print("393216 appels SCB1 conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 5:
        sys.exit("Utiliser python3 -B run_compact68.py normal.rust.o compact.rust.o scb-normal.o scb.o")
    check_fragments()
    scene(*sys.argv[1:3])
    tiles(*sys.argv[3:])
