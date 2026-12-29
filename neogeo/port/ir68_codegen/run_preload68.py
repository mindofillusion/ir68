"""Contrôle du code réellement livré dans la rlib MC68000 de ir68_2d sur SER5."""
import os
from pathlib import Path
import re
import socket
import struct
import subprocess
import sys

from unicorn import Uc, UC_ARCH_M68K, UC_MODE_BIG_ENDIAN
from unicorn.m68k_const import (
    UC_CPU_M68K_M68000, UC_M68K_REG_D0 as D0, UC_M68K_REG_A0 as A0,
    UC_M68K_REG_A7 as SP, UC_M68K_REG_PC as PC, UC_M68K_REG_SR as SR,
)
from object51 import Object


def cpu_for(code):
    cpu = Uc(UC_ARCH_M68K, UC_MODE_BIG_ENDIAN)
    cpu.ctl_set_cpu_model(UC_CPU_M68K_M68000)
    cpu.mem_map(0, 0x40000)
    cpu.mem_write(0x1000, code)
    return cpu


def function(obj, pattern):
    index, = [i for i, name in enumerate(obj.names) if re.fullmatch(pattern, name)]
    assert not any(s[1] in (4, 9) and s[7] == index for s in obj.sh)
    return cpu_for(bytes(obj.contents(index)))


def call(cpu, *args, sret=False):
    stack = struct.pack(">" + "I"*(len(args)+1), 0x400, *args)
    cpu.reg_write(SR, 0x2000)
    cpu.reg_write(SP, 0x8000)
    cpu.reg_write(D0+2, 0x1234fedc)
    cpu.reg_write(D0+3, 0x76543210)
    cpu.mem_write(0x8000, stack)
    cpu.emu_start(0x1000, 0x400, count=100000)
    # Pour le retour de Traffic, la fonction appelée dépile le pointeur caché et
    # déplace l'adresse de retour dans sa case, avant le RTS.
    if sret:
        assert cpu.reg_read(D0) == args[0]
        stack = stack[:4] + stack[:4] + stack[8:]
    assert cpu.reg_read(PC) == 0x400 and cpu.reg_read(SP) == (0x8008 if sret else 0x8004)
    assert cpu.reg_read(D0+2) == 0x1234fedc and cpu.mem_read(0x8000, len(stack)) == stack
    assert cpu.reg_read(D0+3) == 0x76543210
    return cpu.reg_read(D0)



def budget(next_col, y, requested):
    n = min(requested, 21-next_col)
    if n == 0:
        return 0, 0, 0
    hide = int(next_col == 0)
    split = int((y // 16) % 32 + 15 > 32)
    return n, 32*n + 21*hide, n*(1+split) + 2 + hide


def verify(lib, ir):
    # Ce banc cible le contrat du kit Rust 1.85.1 à une unité de génération.
    # Refuser une disposition différente avant de préparer les trois champs.
    source = ir.read_text()
    for method in ("batch", "traffic"):
        body, = re.findall(r"^define [^\n]*7Preload\d+" + method +
                           r"17h[0-9a-f]+E\([^\n]*\n.*?^}", source, re.M | re.S)
        assert "dereferenceable(44) %self" in body
        for offset in (36, 40):
            assert f"getelementptr inbounds i8, ptr %self, i32 {offset}\n" in body
        if method == "traffic":
            assert "sret([6 x i8])" in body
    ar = os.environ.get("IR68_AR", "m68k-linux-gnu-ar")
    files = subprocess.check_output([ar, "t", lib], text=True).splitlines()
    name, = [f for f in files if f.endswith(".o")]
    obj = Object(subprocess.check_output([ar, "p", lib, name]))
    batch = function(obj, r"\.text\._ZN7ir68_2d3map7Preload5batch17h[0-9a-f]+E")
    traffic = function(obj, r"\.text\._ZN7ir68_2d3map7Preload7traffic17h[0-9a-f]+E")
    calls = 0
    for at in range(22):
        for row in range(32):
            # Origines négatives et positives, y compris les décalages de 15 pixels.
            y = (row - (32 if at%2 else 0))*16 + (15 if row%2 else 0)
            state = bytes(36) + struct.pack(">iH", y, at) + bytes(2)
            for cpu in (batch, traffic):
                cpu.mem_write(0x10000, state)
            costs = [budget(at, y, n) for n in range(22-at)]
            pad = b"\x5a\xa5" * 8
            for n in (*range(23), 65535):
                traffic.mem_write(0x11000-len(pad), pad+b"\xff"*6+pad)
                call(traffic, 0x11000, 0x10000, n, sret=True)
                expected = pad + struct.pack(">HHH", *budget(at, y, n)) + pad
                assert traffic.mem_read(0x11000-len(pad), len(expected)) == expected, (at, y, n)
                calls += 1
            cases = {(0, 0), (65535, 65535), (65535, 1), (0, 65535)}
            for _, words, runs in costs[1:]:
                cases.update(((words, runs), (words-1, runs), (words, runs-1),
                              (words+1, 65535), (65535, runs+1)))
            for words, runs in sorted(cases):
                expected = max(n for n, w, r in costs if w <= words and r <= runs)
                result = call(batch, 0x10000, words, runs) & 65535
                assert result == expected, (at, y, words, runs, expected, result)
                calls += 1
            for cpu in (batch, traffic):
                assert cpu.mem_read(0x10000, len(state)) == state
    print(calls, "appels de Preload::traffic et Preload::batch conformes")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("Utiliser python3 -B run_preload68.py libir68_2d.rlib library.ll")
    verify(*map(Path, sys.argv[1:]))
