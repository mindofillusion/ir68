"""Exécuter les deux objets MC68000 et une référence entière indépendante sur SER5."""
import json
from pathlib import Path
import random
import socket
import struct
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE, UC_HOOK_MEM_READ
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


MASK = 0xffffffff
TABLE = 0x10000
MUL = 0x6000
PROFILES = {"position": 832, "small": 13, "fractional": 832,
            "height": 13, "long_track": 16381, "blend": None}


def multiply(cpu, address, size, data):
    # Seul le contrat ABI de __mulsi3 est simulé dans l'objet de rustc.
    left, right = struct.unpack(">II", cpu.mem_read(cpu.reg_read(SP)+4, 8))
    cpu.reg_write(D0, (left*right) & MASK)


def machine(obj, name, size, calls):
    section = obj.names.index(".text." + name)
    code = bytearray(obj.contents(section))
    assert len(code) == size
    count = 0
    for i, s in enumerate(obj.sh):
        if s[7] != section:
            continue
        assert s[1] != 9
        if s[1] == 4:
            for at, info, add in struct.iter_unpack(">IIi", obj.contents(i)):
                symbol = obj.syms[s[6]][info >> 8]
                assert symbol[:2] == ("__mulsi3", 0) and info & 255 == 1 and add == 0
                assert code[at-2:at] == b"\x4e\xb9"
                struct.pack_into(">I", code, at, MUL)
                count += 1
    assert count == calls
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x20000)
    cpu.mem_write(0x1000, bytes(code))
    if calls:
        cpu.mem_write(MUL, b"\x4e\x75")
        cpu.hook_add(UC_HOOK_CODE, multiply, begin=MUL, end=MUL)
    cpu.reg_write(SR, 0x2000)
    saved = {r: 0xabcd0000+r for r in [*range(D0+2, D0+8), *range(A0+2, A0+7)]}
    for reg, value in saved.items():
        cpu.reg_write(reg, value)
    reads = []
    cpu.hook_add(UC_HOOK_MEM_READ, lambda c, access, addr, width, value, user:
                 reads.append((addr, width)), begin=TABLE, end=0x1ffff)
    return cpu, saved, reads


def cases(name, keys):
    rng = random.Random(68000)
    if name == "blend":
        edge = (-32768, -32767, -1, 0, 1, 32766, 32767)
        for a in edge:
            for b in edge:
                for t in range(257):
                    yield (a, b, t), (a*(256-t) + b*t + 128) // 256, []
        for f in range(65536):
            a, b = rng.randint(-32768, 32767), rng.randint(-32768, 32767)
            t = min(f, 256)
            yield (a, b, f), (a*(256-t) + b*t + 128) // 256, []
        return
    n = PROFILES[name]
    if name == "position":
        distances = range(262144)
    else:
        distances = {0, 1, 65535, 65536, 131071, 131072, 196607, 196608, 262143, 262144, MASK}
        for k in range(1, n+1):
            boundary = (k*262144+n-1)//n
            distances.update([boundary-1, boundary, boundary+1])
        distances.update(rng.getrandbits(32) for _ in range(4096))
        distances = sorted(distances)
    for d in distances:
        whole, rem = divmod(d % 262144 * n, 262144)
        t = rem // 1024
        if keys:
            i, j = whole, (whole+1) % n
            value = (keys[i]*(256-t) + keys[j]*t + 128) // 256
            yield (TABLE, d), value, sorted([(TABLE+i*2, 2), (TABLE+j*2, 2)])
        else:
            yield (d,), whole*256+t if name == "fractional" else whole, []


def verify(original, optimized):
    report = json.loads(optimized.with_suffix(".json").read_text())
    assert set(report) == set(PROFILES)
    a, b = (Object(path.read_bytes()) for path in (original, optimized))
    section = ".text.large"
    assert a.contents(a.names.index(section)) == b.contents(b.names.index(section))
    total = before = after = 0
    for name, n in PROFILES.items():
        entry = report[name]
        assert entry["keys"] == n and entry["after"] < entry["before"]
        before += entry["before"]
        after += entry["after"]
        table = name in ("height", "long_track")
        pair = [machine(a, name, entry["before"], 2 if table else 1),
                machine(b, name, entry["after"], 0)]
        keys = []
        if table:
            keys = [(i*17881 & 65535)-32768 for i in range(n)]
            keys[-1] = 32767
            packed = struct.pack(">"+"h"*n, *keys)
            for cpu, _, _ in pair:
                cpu.mem_write(TABLE, packed)
        for count, (args, expected, accesses) in enumerate(cases(name, keys), 1):
            data = struct.pack(">" + "I"*(1+len(args)), 0x400, *(x & MASK for x in args))
            for variant, (cpu, saved, reads) in enumerate(pair):
                reads.clear()
                cpu.mem_write(0x8000, data)
                cpu.reg_write(SP, 0x8000)
                cpu.reg_write(D0, 0x5a5a1234)
                cpu.reg_write(D0+1, 0xa5a5fedc)
                cpu.emu_start(0x1000, 0x400, count=128)
                result = cpu.reg_read(D0)
                assert result == expected & MASK, (name, variant, args, expected, result)
                assert sorted(reads) == accesses, (name, variant, args, reads, accesses)
                assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
                assert cpu.mem_read(0x8000, len(data)) == data
                assert all(cpu.reg_read(r) == value for r, value in saved.items())
        if table:
            for cpu, _, _ in pair:
                assert cpu.mem_read(TABLE, len(packed)) == packed
        total += count
        print(name, count, entry["before"], entry["after"], flush=True)
    print(total, "cas sur les deux objets,", before, "puis", after, "octets")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("Utiliser python3 -B run_motion68.py motion.rust.o motion.o")
    verify(*map(Path, sys.argv[1:]))
