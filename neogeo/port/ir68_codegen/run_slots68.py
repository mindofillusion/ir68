"""Exécution des réservations de colonnes de la rlib MC68000 sur SER5."""
import os
from pathlib import Path
import re
import socket
import struct
import subprocess
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_HOOK_CODE
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


COPY = 0x6000
PAGE = 0x10000
PAD = b"\x5a\xa5"*4


def page(bits):
    # Le bit 0 du mot 0 correspond à la colonne laissée au pilote.
    return PAD + struct.pack(">24H", *((bits >> (16*i)) & 65535 for i in range(24))) + PAD


def member(lib):
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    files = subprocess.check_output([ar, "t", lib], text=True).splitlines()
    name, = [f for f in files if f.endswith(".o")]
    return Object(subprocess.check_output([ar, "p", lib, name]))


def load(lib):
    obj = member(lib)
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x20000)
    addresses = {}

    dep = member(lib.with_name("libir68_3d.rlib"))

    def place(index, obj=obj):
        key = (obj, index)
        if key in addresses:
            return addresses[key]
        assert obj.names[index].startswith((".text._ZN7ir68_2d6sprite", ".text._ZN4core5slice"))
        address = 0x1000 + len(addresses)*0x400
        addresses[key] = address
        code = bytearray(obj.contents(index))
        assert address < 0x6000 and 0 < len(code) <= 0x400
        for j, s in enumerate(obj.sh):
            if s[7] != index:
                continue
            assert s[1] != 9
            if s[1] == 4:
                for at, info, add in struct.iter_unpack(">IIi", obj.contents(j)):
                    ident, ix, offset, *_ = obj.syms[s[6]][info>>8]
                    assert info & 255 == 1, (ident, ix)
                    if not ix and ident == "memcpy":
                        assert add == offset == 0
                        dest = COPY
                    elif not ix:
                        # Les deux instanciations génériques proviennent de la rlib 3D.
                        assert ident.startswith("_ZN4core5slice") and add == offset == 0
                        dest = place(dep.names.index(".text." + ident), dep)
                    elif obj.names[ix].startswith((".rodata.", ".text.unlikely.")):
                        # Les appels de panique et leur texte restent hors mémoire.
                        dest = 0x300000
                    else:
                        assert add == offset == 0
                        dest = place(ix, obj)
                    struct.pack_into(">I", code, at, dest)
        cpu.mem_write(address, bytes(code))
        return address

    entries = {}
    for method in ("conflict", "reserve", "clear"):
        pattern = rf"\.text\._ZN7ir68_2d6sprite7SlotMap{len(method)}{method}17h[0-9a-f]+E"
        index, = [i for i, label in enumerate(obj.names) if re.fullmatch(pattern, label)]
        entries[method] = place(index)
    index, = [i for i, label in enumerate(obj.names)
              if re.fullmatch(r"\.text\._ZN7ir68_2d6sprite7flatten17h[0-9a-f]+E", label)]
    entries["flatten"] = place(index)
    print("Sections liées", [(obj.names[i], obj.sh[i][5]) for obj, i in addresses], flush=True)
    return cpu, entries


def columns(cpu, entry, saved):
    # Tous les alignements pairs modulo quatre, y compris les adresses
    # de mots qui ne sont pas des multiples de quatre.
    reads, writes = [], []
    # Simuler uniquement le contrat de memcpy des deux mots de SCB1.
    # Les appels mémoire de l'API Unicorn ne déclenchent pas les hooks.
    def copy_pair(machine, pc, size, data):
        dst, src, length = struct.unpack(">III", machine.mem_read(machine.reg_read(SP)+4, 12))
        assert length == 4 and dst % 2 == src % 2 == 0
        reads.extend(range(src, src+length))
        writes.extend(range(dst, dst+length))
        machine.mem_write(dst, bytes(machine.mem_read(src, length)))
        machine.reg_write(D0, dst)

    cpu.mem_write(COPY, b"\x4e\x75")
    cpu.hook_add(UC_HOOK_CODE, copy_pair, begin=COPY, end=COPY)
    for hook, trace in [(UC_HOOK_MEM_READ, reads), (UC_HOOK_MEM_WRITE, writes)]:
        cpu.hook_add(hook, lambda c, access, addr, size, value, dest:
                     dest.extend(range(addr, addr+size)), user_data=trace,
                     begin=0x11000, end=0x14fff)
    count = 0
    for tiles in range(17):
        for src in (0x12000, 0x12002):
            for dst in (0x14000, 0x14002):
                payload = bytes((i*73+tiles*17) & 255 for i in range(4*tiles))
                old = b"\xa5" * 64
                reads.clear()
                writes.clear()
                cpu.mem_write(src-len(PAD), PAD+payload+PAD)
                cpu.mem_write(dst-len(PAD), PAD+old+PAD)
                stack = struct.pack(">4I", 0x400, src, tiles, dst)
                cpu.mem_write(0x8000, stack)
                cpu.reg_write(SP, 0x8000)
                cpu.emu_start(entry, 0x400, count=1024)
                assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
                assert cpu.mem_read(0x8000, len(stack)) == stack
                assert all(cpu.reg_read(r) == value for r, value in saved.items())
                assert cpu.reg_read(D0) == dst and cpu.reg_read(D0+1) == 2*tiles
                assert sorted(reads) == list(range(src, src+len(payload))), (tiles, src, reads)
                assert sorted(writes) == list(range(dst, dst+len(payload))), (tiles, dst, writes)
                expected = PAD+payload+old[len(payload):]+PAD
                assert cpu.mem_read(dst-len(PAD), len(expected)) == expected
                count += 1
    print(count, "copies de colonnes conformes", flush=True)


def scene_claims(cpu, entries, saved, scene):
    """Lier les deux appels réels de Canvas::claim à la rlib testée."""
    obj = Object(scene.read_bytes())
    ir = scene.with_suffix(".ll").read_text()
    callers = [i for i, label in enumerate(obj.names)
               if re.fullmatch(r"\.text\._ZN7ir68_2d5frame23Canvas.*5claim17h[0-9a-f]+E", label)]
    assert len(callers) == 2
    canvas, frame = 0x15000, 0x16000
    cpu.mem_write(canvas, struct.pack(">I", frame))
    calls = 0
    for instance, index in enumerate(callers):
        address = 0x6800 + instance*0x400
        label = obj.names[index][6:]
        body, = re.findall(r'^define [^\n]+@"'+re.escape(label)+r'"\([^\n]*\n.*?^}', ir, re.S|re.M)
        assert "icmp eq i8 %0, 5" in body and "store i8 0, ptr %_12" in body
        offsets = re.findall(r"getelementptr inbounds i8, ptr %_12, i32 (\d+)", body)
        slots, error, reserved = map(int, offsets)
        assert error == 2 and error+2 <= reserved <= slots-2 and slots+48 < 4096
        code = bytearray(obj.contents(index))
        assert len(code) < 0x400
        j, = [j for j, s in enumerate(obj.sh) if s[1] in (4, 9) and s[7] == index]
        assert obj.sh[j][1] == 4
        at, info, add = struct.unpack(">IIi", obj.contents(j))
        target, ix, *_ = obj.syms[obj.sh[j][6]][info>>8]
        assert not ix and info & 255 == 1 and not add
        assert re.fullmatch(r"_ZN7ir68_2d6sprite7SlotMap7reserve17h[0-9a-f]+E", target)
        struct.pack_into(">I", code, at, entries["reserve"])
        cpu.mem_write(address, bytes(code))
        for first in range(1, 381):
            width = min(381-first, (first*37 % 45)+1)
            state = bytearray(4096)
            state[0] = 5
            cpu.mem_write(frame, bytes(state))
            used = set()
            for a, n in [(first, width), (1, 1), (380, 1), (1, 380), (9, 4)]:
                wanted = set(range(a, a+n))
                conflict = wanted & used
                success = state[0] == 5 and not conflict
                if success:
                    used.update(wanted)
                    struct.pack_into(">H", state, reserved, len(used))
                    for column in wanted:
                        pos = slots+2*(column//16)
                        word = struct.unpack_from(">H", state, pos)[0]
                        struct.pack_into(">H", state, pos, word | (1 << (column%16)))
                elif state[0] == 5:
                    state[0] = 0
                    struct.pack_into(">H", state, error, min(conflict))
                stack = struct.pack(">4I", 0x400, canvas, a, n)
                cpu.mem_write(0x8000, stack)
                cpu.reg_write(SP, 0x8000)
                cpu.emu_start(address, 0x400, count=2048)
                assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004
                assert cpu.mem_read(0x8000, len(stack)) == stack
                assert all(cpu.reg_read(r) == value for r, value in saved.items())
                assert cpu.reg_read(D0) == success, (label, a, n, success)
                assert cpu.mem_read(frame, len(state)) == state, (label, a, n, first, width)
                calls += 1
    print(calls, "appels de Canvas::claim conformes", flush=True)


def verify(lib, scene):
    cpu, entries = load(lib)
    cpu.reg_write(SR, 0x2000)
    saved = {r: 0x78900000+r for r in [*range(D0+2, D0+8), *range(A0+2, A0+7)]}
    for reg, value in saved.items():
        cpu.reg_write(reg, value)

    scene_claims(cpu, entries, saved, scene)

    def call(method, first, length):
        data = struct.pack(">4I", 0x400, PAGE, first, length)
        cpu.mem_write(0x8000, data)
        cpu.reg_write(SP, 0x8000)
        cpu.reg_write(D0, 0x5a5a1234)
        cpu.reg_write(D0+1, 0xa5a5fedc)
        cpu.emu_start(entries[method], 0x400, count=2048)
        assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == 0x8004, (method, first, length)
        assert cpu.mem_read(0x8000, len(data)) == data
        assert all(cpu.reg_read(r) == value for r, value in saved.items()), (method, first, length)
        # Avec ce kit, D0.W contient le discriminant et D1.W la colonne.
        tag = cpu.reg_read(D0) & 65535
        if method != "clear":
            assert tag in (0, 1)
        return cpu.reg_read(D0+1) & 65535 if tag else None

    def check(first, length, bits):
        mask = ((1 << length)-1) << first
        overlap = mask & bits
        expected = (overlap & -overlap).bit_length()-1 if overlap else None
        before = page(bits)
        cpu.mem_write(PAGE-len(PAD), before)
        for method in ("conflict", "reserve"):
            result = call(method, first, length)
            assert result == expected, (method, first, length, bits, result, expected)
            after = page(mask | bits) if not overlap and method == "reserve" else before
            assert cpu.mem_read(PAGE-len(PAD), len(after)) == after, (method, first, length, bits)

    cases = 0
    for first in range(1, 381):
        for length in range(1, 382-first):
            for bits in (0, 1 << (first+length-1), (1 << (first-1)) | (1 << (first+length))):
                check(first, length, bits)
                cases += 1
    print(cases, "cas couvrant toutes les plages", flush=True)
    for word in range(65536):
        check(16, 16, word << 16)
        cases += 1
    cpu.mem_write(PAGE-len(PAD), page((1 << 384)-1))
    call("clear", 0, 0)
    assert cpu.mem_read(PAGE-len(PAD), len(page(0))) == page(0)
    print(2*cases+1, "appels conformes de SlotMap")
    columns(cpu, entries["flatten"], saved)


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("Utiliser python3 -B run_slots68.py libir68_2d.rlib scene26.o")
    verify(*map(Path, sys.argv[1:]))
