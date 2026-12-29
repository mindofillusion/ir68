"""Vérifier les interpolations et les plateformes de la rlib MC68000 sur SER5."""
from pathlib import Path
import random
import socket
import struct
import sys

from run_scroll68 import D0, call, load


METHODS = {
    "sample": "8platform6Moving6sample",
    "tracker": "4view7Tracker6sample",
    "between": "4view5Phase7between",
    "new": "8platform6Moving3new",
    "advance": "8platform6Moving7advance",
}
OUT, SRC, TMP = 0x10002, 0x11002, 0x12002
BOUND = 1 << 28

def expect(old, now, phase):
    delta = [y-x for x,y in zip(old, now)]
    if phase == -1 or any(not -32768 <= d <= 32767 for d in delta):
        return now
    return tuple(x + ((phase*d+16384) >> 15) for x,d in zip(old, delta))


def sample(cpu, entry, key, phase, old, now):
    cpu.mem_write(OUT-2, b"\x75"*22)
    if key == "between":
        cpu.mem_write(SRC, struct.pack(">ii", *old))
        cpu.mem_write(TMP, struct.pack(">ii", *now))
        call(cpu, entry[key], OUT, phase, SRC, TMP, sret=True)
    else:
        cpu.mem_write(SRC, struct.pack(">iiiii", *old, *now, 4096))
        call(cpu, entry[key], OUT, SRC, phase, sret=True)
    expected = expect(old, now, phase)
    assert cpu.mem_read(OUT-2, 12) == struct.pack(">HiiH", 0x7575, *expected, 0x7575), (
        key, phase, old, now, expected, cpu.mem_read(OUT, 8).hex())


def tracker(cpu, entry, phase, old, now, a, b):
    # Le kit place les deux caméras puis les deux positions avant Follow.
    data = struct.pack(">8i", *old, *now, *a, *b) + bytes(14)
    cpu.mem_write(SRC, data)
    cpu.mem_write(OUT-2, b"\x75"*22)
    call(cpu, entry["tracker"], OUT, SRC, phase, sret=True)
    result = struct.pack(">H4ihH", 0x7575, *expect(old, now, phase),
                         *expect(a, b, phase), phase, 0x7575)
    assert cpu.mem_read(OUT-2, 22) == result, (phase, old, now, a, b)
    assert cpu.mem_read(SRC, len(data)) == data


def positions(cpu, entry):
    rng = random.Random(68000)
    count = 0
    for phase in range(-1, 32768):
        old = (100000, -100000)
        now = (old[0]+32767, old[1]-32768)
        sample(cpu, entry, "sample", phase, old, now)
        count += 1
        if phase % 16 == 0 or phase in (-1, 32767):
            dx = rng.randint(-32768, 32767)
            dy = rng.randint(-32768, 32767)
            tracker(cpu, entry, phase, (40000, 70000), (40000+dx, 70000+dy), old, now)
            count += 1
    for x, y in [(-2**31, 2**31-1), (2**31-1, -2**31), (0, 32768), (0, -32769),
                 (2**31-1, 2**31-2), (-2**31, -2**31+1), (0, 0), (0, 1), (0, -1)]:
        for phase in (-1, 0, 1, 8192, 16383, 16384, 16385, 32767):
            sample(cpu, entry, "between", phase, (x, 30), (y, 100))
            sample(cpu, entry, "between", phase, (30, x), (100, y))
            tracker(cpu, entry, phase, (1, 2), (10, 9), (30, x), (100, y))
            count += 3
    print(count, "interpolations et vues")


def platforms(cpu, entry):
    coords = [-BOUND-1, -BOUND, -BOUND+1, 0, BOUND-1, BOUND, BOUND+1]
    count = 0
    for x in coords:
        for y in coords:
            for width in (0, 1, 256, 65535):
                cpu.mem_write(SRC, struct.pack(">ii", x, y))
                cpu.mem_write(OUT-2, b"\x75"*26)
                call(cpu, entry["new"], OUT, SRC, width, sret=True)
                valid = width > 0 and max(abs(x), abs(y)) <= BOUND
                assert cpu.mem_read(OUT, 2) == struct.pack(">H", valid), (x, y, width)
                assert cpu.mem_read(OUT-2, 2) == cpu.mem_read(OUT+22, 2) == b"uu"
                count += 1
                if not valid:
                    continue
                initial = struct.pack(">5i", x, y, x, y, width << 8)
                assert cpu.mem_read(OUT+2, 20) == initial
                for dx in (-32768, -1, 0, 1, 32767):
                    for dy in (-32768, -1, 0, 1, 32767):
                        cpu.mem_write(OUT+2, struct.pack(">5i", 0, 0, x, y, width << 8))
                        word = ((dx & 65535) << 16) | (dy & 65535)
                        call(cpu, entry["advance"], OUT+2, word)
                        allowed = max(abs(x+dx), abs(y+dy)) <= BOUND
                        assert (cpu.reg_read(D0) & 255) == allowed, (x, y, dx, dy)
                        expected = struct.pack(">5i", x, y, x+dx, y+dy, width << 8) if allowed else initial
                        assert cpu.mem_read(OUT+2, 20) == expected, (
                            x, y, dx, dy, allowed, struct.unpack(">5i", cpu.mem_read(OUT+2, 20)))
                        assert cpu.mem_read(OUT, 2) == b"\x00\x01" and cpu.mem_read(OUT+22, 2) == b"uu"
                        count += 1
    print(count, "créations et déplacements")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if len(sys.argv) != 2 or not __debug__:
        sys.exit("python3 -B run_motion2d68.py build/scene/libir68_2d.rlib")
    cpu, entry = load(Path(sys.argv[1]), METHODS)
    platforms(cpu, entry)
    positions(cpu, entry)
