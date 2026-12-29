"""Exécuter les deux objets MC68000 et une référence entière indépendante sur SER5."""
import json
from pathlib import Path
import os
import re
import subprocess
import socket
import struct
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


MASK = 0xffffffff
TABLE = 0x10000
MUL = 0x6000
DIV = MUL + 4


def arithmetic(cpu, address, size, data):
    left, right = struct.unpack(">II", cpu.mem_read(cpu.reg_read(SP)+4, 8))
    cpu.reg_write(D0, (left*right if address == MUL else left//right) & MASK)


def machine(obj, name, calls=None):
    section, = [i for i, label in enumerate(obj.names) if re.fullmatch(r"\.text\."+name, label)]
    code = bytearray(obj.contents(section))
    count = 0
    for i, s in enumerate(obj.sh):
        if s[7] != section:
            continue
        assert s[1] != 9
        if s[1] == 4:
            for at, info, add in struct.iter_unpack(">IIi", obj.contents(i)):
                symbol, idx, *_ = obj.syms[s[6]][info >> 8]
                assert info & 255 == 1
                if symbol in ("__mulsi3", "__udivsi3"):
                    assert idx == 0 and add == 0 and code[at-2:at] == b"\x4e\xb9"
                    if calls is not None:
                        assert symbol == "__mulsi3"
                    target = MUL if symbol == "__mulsi3" else DIV
                else:
                    # Les branches de panique et leur texte restent hors mémoire.
                    assert idx and calls is None and obj.names[idx].startswith(
                        (".text.unlikely._ZN4core9panicking", ".rodata."))
                    target = 0x300000
                struct.pack_into(">I", code, at, target)
                count += 1
    if calls is not None:
        assert count == calls
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x80000)
    cpu.mem_write(0x1000, bytes(code))
    if count:
        for address in (MUL, DIV):
            cpu.mem_write(address, b"\x4e\x75")
            cpu.hook_add(UC_HOOK_CODE, arithmetic, begin=address, end=address)
    cpu.reg_write(SR, 0x2000)
    saved = {r: 0xabcd0000+r for r in [*range(D0+2, D0+8), *range(A0+2, A0+7)]}
    for reg, value in saved.items():
        cpu.reg_write(reg, value)
    return cpu, saved


def call(machine, *args):
    cpu, saved = machine
    data = struct.pack(">"+"I"*(1+len(args)), 0x400, *(x & MASK for x in args))
    cpu.mem_write(0x8000, data)
    cpu.reg_write(SP, 0x8000)
    cpu.reg_write(D0, 0x5a5a1234)
    cpu.reg_write(D0+1, 0xa5a5fedc)
    cpu.emu_start(0x1000, 0x400, count=512)
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004, (args, hex(cpu.reg_read(PC)), hex(cpu.reg_read(SP)))
    assert cpu.mem_read(0x8000, len(data)) == data
    assert all(cpu.reg_read(r) == value for r, value in saved.items())
    return cpu.reg_read(D0)


def weight(t, n):
    t = min(t, n)
    return (3*n*t*t - 2*t**3 + n*n//2) // (n*n)


def library(lib, pattern):
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    files = subprocess.check_output([ar, "t", lib], text=True).splitlines()
    name, = [f for f in files if f.endswith(".o")]
    return machine(Object(subprocess.check_output([ar, "p", lib, name])), pattern)


def steering(lib):
    m = library(lib, r"_ZN10ir68_guide8Steering4lane17h[0-9a-f]+E")
    count = 0
    for fixed in range(256):
        m[0].mem_write(TABLE, bytes([0, fixed])+bytes(6))
        assert call(m, TABLE, 0) & 255 == min(fixed, 64)
        count += 1
    for a, b, lo, hi in [(52, 16, 12, 54), (0, 64, -32768, 32767),
                         (64, 0, -128, 128), (2, 45, -1, 0), (1, 1, 0, 32767)]:
        record = struct.pack(">BBBBhh", 1, a, b, 0, lo, hi)
        m[0].mem_write(TABLE, record)
        for x in range(-32768, 32768):
            t = (min(hi, max(x, lo))-lo)*256//(hi-lo)
            w = weight(t, 256)
            expected = (a*(256-w)+b*w+128)//256
            result = call(m, TABLE, x) & 255
            assert result == expected, (a, b, lo, hi, x, result, expected)
            count += 1
        assert m[0].mem_read(TABLE, 8) == record
    print(count, "appels de Steering::lane conformes", flush=True)


def bend(lib):
    m = library(lib, r"_ZN9ir68_race4bend17h[0-9a-f]+E")
    count = 0
    for size, length in [(2, 1024), (3, 21), (11, 65535), (65543, 65535)]:
        keys = [((i*1931 & 65535)-32768, 32767-(i*30271 & 65535)) for i in range(size)]
        keys[1] = (32767, -32768)
        packed = b"".join(struct.pack(">hh", *k) for k in keys)
        m[0].mem_write(TABLE, packed)
        for at in range(length+1):
            idx, rem = divmod(at*(size-1), length)
            w = weight(rem*1024//length, 1024)
            following = min(idx+1, size-1)
            pair = [(a*(1024-w)+b*w+512)//1024 for a, b in zip(keys[idx], keys[following])]
            expected = (pair[0] & 65535) << 16 | (pair[1] & 65535)
            result = call(m, TABLE, size, at, length)
            assert result == expected, (size, length, at, hex(result), hex(expected))
            count += 1
        assert m[0].mem_read(TABLE, len(packed)) == packed
    print(count, "appels de bend conformes", flush=True)


def check_weights(original, optimized):
    report = json.loads(optimized.with_suffix(".json").read_text())
    a, b = [Object(path.read_bytes()) for path in (original, optimized)]
    for name, bits in (("lane_weight", 8), ("bend_weight", 10)):
        entry = report[name]
        assert entry["kind"] == f"ease-q{bits}" and entry["after"] < entry["before"]
        machines = machine(a, name, 2), machine(b, name, 0)
        for x in range(65536):
            expected = weight(x, 1 << bits)
            for m in machines:
                assert call(m, x) == expected, (name, x, expected)
        print(name, "65536 poids conformes sur les deux objets", flush=True)


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 5:
        sys.exit("Utiliser python3 -B run_ease68.py easing.rust.o easing.o libir68_guide.rlib libir68_race.rlib")
    check_weights(Path(sys.argv[1]), Path(sys.argv[2]))
    steering(Path(sys.argv[3]))
    bend(Path(sys.argv[4]))
