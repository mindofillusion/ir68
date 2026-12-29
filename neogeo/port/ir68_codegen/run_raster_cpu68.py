"""Deuxième exécution des cas sensibles sur le cœur CPU du banc Geolith."""
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile

from run_raster68 import reference
from run_scroll68 import MUL, load
from verify68 import run


# Ces routines locales ne sont liées qu'au banc. Les divisions des
# triangles retenus ont un diviseur et un quotient signés sur 16 bits.
SUPPORT = """
    bra.s product
    bra.s unsupported
    bra.s quotient
unsupported:
    bra.s unsupported
quotient:
    move.l 4(%sp),%d0
    divs.w 10(%sp),%d0
    bvs.s unsupported
    ext.l %d0
    rts
product:
    move.w 6(%sp),%d0
    mulu.w 10(%sp),%d0
    move.w 4(%sp),%d1
    mulu.w 10(%sp),%d1
    swap %d1
    clr.w %d1
    add.l %d1,%d0
    move.w 6(%sp),%d1
    mulu.w 8(%sp),%d1
    swap %d1
    clr.w %d1
    add.l %d1,%d0
    rts
"""


def support():
    with tempfile.TemporaryDirectory() as work:
        obj = Path(work)/"support.o"
        binary = Path(work)/"support.bin"
        subprocess.run([os.environ.get("IR68_AS", "m68k-linux-gnu-as"), "-m68000", "-o", obj],
                       input=SUPPORT, text=True, check=True)
        subprocess.run([os.environ.get("IR68_OBJCOPY", "m68k-linux-gnu-objcopy"),
                        "-O", "binary", "-j", ".text", obj, binary], check=True)
        return binary.read_bytes()


INPUT, DATA, STACK = 0x100002, 0x101002, 0x10fee0


def image(lib, methods, helpers):
    # Le chargeur sert uniquement à résoudre les relocations ELF.
    linked, entries = load(lib, methods)
    memory = bytearray(0x110000)
    memory[0x1000:MUL] = linked.mem_read(0x1000, MUL-0x1000)
    memory[MUL:MUL+len(helpers)] = helpers

    def execute(method, size, *args):
        buf = struct.pack(">"+"I"*(1+len(args)), 0x400, *args)
        memory[STACK:STACK+len(buf)] = buf
        regs = [0xabcd0000+i for i in range(15)]+[STACK]
        result = run(memory, regs, entries[method], 0x400, DATA, DATA+size, 0x10c000)
        assert result[15] == STACK+4 and result[2:8] == regs[2:8] and result[10:15] == regs[10:15]
        assert memory[STACK:STACK+len(buf)] == buf
        return result[0]

    return memory, execute


def check(folder):
    helpers = support()
    mem, execute = image(folder/"libir68_2d.rlib", {"step": "8platform4Body4step"}, helpers)
    for cell, x, flags in ((0, 4096, 0), (1, 0, 0x10000), (2, 4096, 0)):
        mem[INPUT+15] = cell
        struct.pack_into(">IIHHiiiihh", mem, DATA, INPUT, 12, 4, 3, 0, 4096, 4096, 4096, 4096, 0)
        assert execute("step", 32, DATA, 0) & 0xffffff == flags
        assert struct.unpack_from(">ii", mem, DATA+12) == (x, 4096)
    mem, execute = image(folder/"libir68_3d.rlib", {"paint": "4fill4Span5paint"}, helpers)
    for color in range(16):
        struct.pack_into(">HHBx", mem, INPUT, 0, 320, color)
        assert execute("paint", 32000, INPUT, DATA, 199) & 1
        for plane in range(4):
            start = DATA+8000*plane
            assert mem[start:start+8000] == bytes(7960)+bytes([255*(color >> plane & 1)])*40
    methods = {"cover": "8coverage8Coverage5cover", "hidden": "8coverage8Coverage6hidden"}
    mem, execute = image(folder/"libir68_3d.rlib", methods, helpers)
    for p in [(10, 4, 18, 12, 12, 24), (204, 2, 111, 58, 106, 192), (1, 0, 1, 1, 1, 2)]:
        struct.pack_into(">6h", mem, INPUT, *p)
        mem[DATA:DATA+8000] = bytes(8000)
        assert execute("hidden", 0, DATA, INPUT) & 1 == 0
        assert execute("cover", 8000, DATA, INPUT) & 1
        assert mem[DATA:DATA+8000] == reference(p)
        assert execute("hidden", 0, DATA, INPUT) & 1
    print("Cœur Geolith, 28 appels de rendu et de mouvement conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or not __debug__:
        raise SystemExit("SER5 uniquement, avec les assertions activées")
    check(Path(sys.argv[1]))
