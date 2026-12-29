"""Banc des deux axes de caméra et des lignes de tuiles sur SER5."""
import os
from pathlib import Path
import random
import re
import socket
import struct
import subprocess
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_HOOK_CODE, UC_MEM_READ
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


MUL = 0x7000


def member(lib):
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    files = subprocess.check_output([ar, "t", lib], text=True).splitlines()
    name, = [f for f in files if f.endswith(".o")]
    return Object(subprocess.check_output([ar, "p", lib, name]))


def load(lib, methods=None):
    main = member(lib)
    crate = lib.stem[3:]
    objects = [main]
    if crate != "ir68_3d":
        objects.append(member(lib.with_name("libir68_3d.rlib")))
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x40000)
    addresses = {}

    def product(machine, address, size, data):
        a, b = struct.unpack(">II", machine.mem_read(machine.reg_read(SP)+4, 8))
        machine.reg_write(D0, (a*b) & 0xffffffff)

    cpu.mem_write(MUL, b"\x4e\x75")
    cpu.hook_add(UC_HOOK_CODE, product, begin=MUL, end=MUL)

    def copy(machine, address, size, data):
        dst, src, count = struct.unpack(">III", machine.mem_read(machine.reg_read(SP)+4, 12))
        assert count <= 32000 and src+count <= 0x40000 and dst+count <= 0x40000
        machine.mem_write(dst, bytes(machine.mem_read(src, count)))
        machine.reg_write(D0, dst)

    cpu.mem_write(MUL+2, b"\x4e\x75")
    cpu.hook_add(UC_HOOK_CODE, copy, begin=MUL+2, end=MUL+2)

    def divide(machine, address, size, data):
        a, b = struct.unpack(">ii", machine.mem_read(machine.reg_read(SP)+4, 8))
        assert b and (a, b) != (-2**31, -1)
        q = abs(a)//abs(b)
        machine.reg_write(D0, (-q if (a < 0) != (b < 0) else q) & 0xffffffff)

    cpu.mem_write(MUL+4, b"\x4e\x75")
    cpu.hook_add(UC_HOOK_CODE, divide, begin=MUL+4, end=MUL+4)

    def place(obj, index):
        key = (obj, index)
        if key in addresses:
            return addresses[key]
        name = obj.names[index]
        if name.startswith((".rodata..Lanon.", ".text.unlikely.")):
            # Une consultation du diagnostic de panique doit échouer hors mémoire.
            return 0x500000
        assert name.startswith((".text.", ".rodata.")), name
        address = 0x1000 + len(addresses)*0x800
        addresses[key] = address
        code = bytearray(obj.contents(index))
        assert address < MUL and 0 < len(code) <= 0x800, (name,len(code))
        for j, s in enumerate(obj.sh):
            if s[7] != index:
                continue
            assert s[1] != 9
            if s[1] == 4:
                for at, info, add in struct.iter_unpack(">IIi", obj.contents(j)):
                    ident, ix, offset, *_ = obj.syms[s[6]][info>>8]
                    assert info & 255 == 1, (ident, ix)
                    if ix:
                        target = place(obj, ix)
                    elif ident == "__mulsi3":
                        target = MUL
                    elif ident == "__divsi3":
                        target = MUL+4
                    elif ident == "memcpy":
                        target = MUL+2
                    else:
                        matches = [(dep, rec[1]) for dep in objects for symbols in dep.syms.values()
                                   for rec in symbols if rec[0] == ident and rec[1] and rec[2] == 0]
                        assert len(matches) == 1, (ident, name)
                        target = place(*matches[0])
                    struct.pack_into(">I", code, at, target+offset+add)
        cpu.mem_write(address, bytes(code))
        return address

    entries = {}
    if methods is None:
        methods = {"anchored": "3map6Camera8anchored", "layer": "3map6Camera5layer",
                   "span": "3map8RowWords4span"}
    for method, symbol in methods.items():
        pattern = rf"\.text\._ZN7{crate}{symbol}17h[0-9a-f]+E"
        index, = [i for i, label in enumerate(main.names) if re.fullmatch(pattern, label)]
        entries[method] = place(main, index)
        print(method, main.sh[index][5])
    print("sections liées", sum(len(obj.contents(i)) for obj, i in addresses))
    return cpu, entries


def call(cpu, address, *args, sret=False, limit=4096):
    stack = struct.pack(">"+"I"*(1+len(args)), 0x400, *(n & 0xffffffff for n in args))
    cpu.reg_write(SR, 0x2000)
    cpu.reg_write(SP, 0x8000)
    saved = {r: 0xabcd0000+r for r in [*range(D0+2, D0+8), *range(A0+2, A0+7)]}
    for reg, value in saved.items():
        cpu.reg_write(reg, value)
    cpu.mem_write(0x8000, stack)
    cpu.emu_start(address, 0x400, count=limit)
    if sret:
        assert cpu.reg_read(D0) == args[0]
        stack = stack[:4] + stack[:4] + stack[8:]
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == (0x8008 if sret else 0x8004)
    assert cpu.mem_read(0x8000, len(stack)) == stack
    assert all(cpu.reg_read(r) == value for r, value in saved.items())



OUT, INPUT, TARGET, ROW = 0x10002, 0x11002, 0x12002, 0x13002


def cameras(cpu, entry):
    rng = random.Random(68000)
    cases = [(-2**31, 0), (0, 0), (1, 0), (40960, 160), (40961, 160),
             (16776961, 65535), (2**31-1, 65535), (2**31-1, 0)]
    samples = [(16, 16), (320, 224), (336, 240), (512, 464),
               (16, 65535*16), (65535*16, 16), (65535*16, 65535*16)]
    def check(mode, position, factors, expected):
        stack = [OUT]
        if mode == "anchored":
            stack.append(INPUT)
        cpu.mem_write(TARGET, struct.pack(">ii", *position))
        word = ((factors[0] & 65535) << 16) | (factors[1] & 65535)
        cpu.mem_write(OUT-2, b"\x75"*12)
        call(cpu, entry[mode], *stack, TARGET, word, sret=True)
        actual = cpu.mem_read(OUT-2, 12)
        assert actual == struct.pack(">HiiH", 0x7575, *expected, 0x7575), (
            mode, position, factors, expected, actual.hex())

    for w, h in samples:
        cpu.mem_write(INPUT, struct.pack(">ii", w, h))
        for x, ax in cases:
            for y, ay in cases:
                expected = [max(0, min(p-a*256, (n-s)*256)) for p,a,n,s in
                            [(x, ax, w, 320), (y, ay, h, 224)]]
                check("anchored", [x,y], [ax,ay], expected)
    print("anchored", len(cases)**2*len(samples))
    fixed = [0, 1, 127, 255, 256, 32767, 32768, 65535, 65536, 65537,
             (16*65535-320)*256]
    ratios = [-32768, -257, -128, -1, 0, 1, 64, 128, 256, 257, 32767]
    def layer(q, r):
        check("layer", q, r, [v*k//65536 for v,k in zip(q, r)])
    for q in fixed:
        for r in ratios:
            for s in ratios:
                layer([q, fixed[-1]-q], [r,s])
    for r in range(-32768, 32768):
        layer([rng.randrange(fixed[-1]+1), rng.randrange(fixed[-1]+1)], [r, -1-r])
    print("layer", len(fixed)*len(ratios)**2 + 65536)


def rows(cpu, entry):
    tiles = [((0x1042+i*323)&65535, (0xe037-i*631)&65535) for i in range(64)]
    edge = (0xaa00, 0xbb00)
    cpu.mem_write(ROW, b"".join(struct.pack(">HH", *t) for t in tiles))
    def watch(machine, access, addr, size, value, data):
        if 0x7800 <= addr and addr+size <= 0x8020:
            return
        if access == UC_MEM_READ:
            assert ROW+4*lo <= addr and addr+size <= ROW+4*hi, (addr, size, case)
            return
        assert any(start <= addr and addr+size <= start+count*2
                   for start in [OUT+dest*2, OUT+42+dest*2]), (addr, size, case)
    hook = cpu.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, watch)
    total = 0
    for length in (0, 1, 4, 20, 21, 22, 64):
        for dest in range(22):
            for count in range(22-dest):
                for x in sorted({-2**31, -22, -count, -2, -1, 0, 1, 3,
                                 length-count, length-count+1, length-1, length, 2**31-1}):
                    case = length, dest, count, x
                    lo, hi = max(0, x), min(length, x+count)
                    cpu.mem_write(OUT-2, b"\x75"*88)
                    expected = bytearray(b"\x75"*88)
                    for i in range(count):
                        tid, attr = tiles[x+i] if 0 <= x+i < length else edge
                        struct.pack_into(">H", expected, 2+(i+dest)*2, tid)
                        struct.pack_into(">H", expected, 44+(i+dest)*2, attr)
                    call(cpu, entry["span"], OUT, ROW, length, 0xaa00bb00, x, dest, count)
                    actual = cpu.mem_read(OUT-2, 88)
                    assert actual == expected, (case, expected.hex(), actual.hex())
                    total += 1
    cpu.hook_del(hook)
    print("span", total)


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or not __debug__:
        raise SystemExit("SER5 uniquement, avec les assertions activées")
    cpu, entry = load(Path(sys.argv[1])/"libir68_2d.rlib")
    rows(cpu, entry)
    cameras(cpu, entry)
