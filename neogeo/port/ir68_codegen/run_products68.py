"""Banc différentiel M68000 du lot 2, à exécuter sur SER5 sous verrou."""
import argparse
import itertools
import json
import os
import subprocess
import tempfile
import random
import socket
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (UC_CPU_M68K_M68000, UC_M68K_REG_D0, UC_M68K_REG_D1,
                               UC_M68K_REG_A7, UC_M68K_REG_PC, UC_M68K_REG_SR)
from object51 import Object
from products68 import metrics, schedule

EDGES = (-32768, -32767, -16384, -1, 0, 1, 21845, 32766, 32767)
MASK = 0xffffffff


def signed(value, width):
    sign = 1 << (width-1)
    return (value & (sign-1)) - (value & sign)


def execute(name, binary, cases):
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x10000)
    entry, sp, stop = 0x1000, 0x8000, 0x400
    cpu.mem_write(entry, binary)
    cpu.reg_write(UC_M68K_REG_SR, 0x2000)
    count = 0
    for args, expected in cases:
        stack = struct.pack(">I", stop) + b"".join(struct.pack(">i", x) for x in args)
        cpu.mem_write(sp, stack)
        cpu.reg_write(UC_M68K_REG_A7, sp)
        cpu.reg_write(UC_M68K_REG_D0, 0xa5a5a5a5)
        cpu.reg_write(UC_M68K_REG_D1, 0x5a5a5a5a)
        cpu.emu_start(entry, stop, count=32)
        result = cpu.reg_read(UC_M68K_REG_D0) & MASK
        if (result != expected & MASK or cpu.reg_read(UC_M68K_REG_A7) != sp+4
                or cpu.reg_read(UC_M68K_REG_PC) != stop or cpu.mem_read(sp, len(stack)) != stack):
            raise AssertionError((name, args, expected, result))
        count += 1
    return count


def samples(n):
    yield from itertools.product(EDGES, repeat=n)
    rng = random.Random(68000+n)
    for _ in range(512):
        yield tuple(rng.randrange(-32768, 32768) for _ in range(n))


def assembled(programs):
    # Un seul assemblage évite de relancer vasm pour chaque fonction.
    with tempfile.TemporaryDirectory(dir=Path.cwd()) as temp:
        src = Path(temp)/'all.s'
        out = src.with_suffix('.bin')
        src.write_text(''.join(f'    {line}\n' for code in programs for line in code))
        subprocess.run([os.environ['IR68_VASM'], '-quiet', '-m68000', '-Fbin',
                        '-o', out, src], check=True)
        blob = out.read_bytes()
    chunks = [metrics(code)[0] for code in programs]
    if b''.join(chunks) != blob:
        raise AssertionError('Écart entre vasm et les encodages du modèle')
    return chunks


def run(optimized, reference):
    routines = {
        "square": (1, lambda x: x*x),
        "speed2": (2, lambda x,y: x*x+y*y),
        "balance": (2, lambda x,y: x*x-y*y),
        "common": (3, lambda x,y,z: x*y-x*z),
        "high": (2, lambda x,y: (x*y) >> 16),
        "q10": (2, lambda x,y: signed((x*y) >> 10,16)),
        "q15": (2, lambda x,y: signed((x*y) >> 15,16)),
    }
    obj = Object(optimized.read_bytes())
    old = Object(reference.read_bytes())
    info = json.loads(optimized.with_suffix(".json").read_text())
    rows = {}
    for name, (n, expected) in routines.items():
        section = ".text."+name
        binary = bytes(obj.contents(obj.names.index(section)))
        before = len(old.contents(old.names.index(section)))
        stats = info[name]["timing"]["selected"]
        if len(binary) != stats["bytes"]:
            raise AssertionError(name)
        count = execute(name, binary, ((args, expected(*args)) for args in samples(n)))
        rows[name] = dict(reference=before, cases=count, **stats)

    # Cas indépendants du choix de factorisation effectué par rustc.
    count = 0
    shifts = list(itertools.product((False, True), range(32)))
    programs = [schedule([(6,10,1)], k, short)[0] for short, k in shifts]
    for (short, shift), binary in zip(shifts, assembled(programs)):
        cases = (((x,y), signed((x*y) >> shift, 16 if short else 32))
                 for x,y in itertools.product(EDGES, repeat=2))
        count += execute(("shift", shift, short), binary, cases)

    # Toutes les associations de deux produits à trois arguments.
    # Les résultats des sommes sont pris modulo 2^32 avant le décalage.
    mixes = list(itertools.product(range(3),range(3),range(3),range(3),(-1,1)))
    programs = [schedule([(6+4*a, 6+4*b, 1), (6+4*c, 6+4*d, sign)], 10, True)[0]
                for a,b,c,d,sign in mixes]
    for (a,b,c,d,sign), binary in zip(mixes, assembled(programs)):
        cases = ((v, signed(signed(v[a]*v[b]+sign*v[c]*v[d], 32) >> 10, 16))
                 for v in itertools.product((-32768, -1, 0, 32767), repeat=3))
        count += execute((a,b,c,d,sign), binary, cases)
    return dict(functions=rows, object_cases=sum(r["cases"] for r in rows.values()),
                synthetic_cases=count, bytes_reference=sum(r["reference"] for r in rows.values()),
                bytes_selected=sum(r["bytes"] for r in rows.values()))


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        raise SystemExit("Banc réservé au SSD de SER5")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("optimized", type=Path)
    parser.add_argument("reference", type=Path)
    args = parser.parse_args()
    print(json.dumps(run(args.optimized, args.reference), indent=2))
