"""Contrôler le placement 2D et les écritures planaires 3D des rlib sur SER5."""
from pathlib import Path
import random
import socket
import struct
import sys

from run_scroll68 import D0, call, load


OUT, GRID, POS, DATA = 0x10002, 0x11002, 0x12002, 0x13002


def placement(folder):
    cpu, entry = load(folder/"libir68_2d.rlib", {"spawn": "8platform4Body5spawn"})
    cpu.mem_write(GRID, struct.pack(">IIHH", DATA, 12, 4, 3))
    total = 0
    for solid in (None, 0, 1, 6, 11):
        cells = bytearray(36)
        if solid is not None:
            cells[solid*3] = 1
        cpu.mem_write(DATA, bytes(cells))
        for w, h in ((1, 1), (32, 16), (16, 32), (0, 1), (1, 0), (64, 48), (65, 1), (7, 17)):
            for x in (-1, 0, 1, 4095, 4096, 8192, 8193, 2**31-1):
                for y in (0, -1, 1, 4096, 8192, 8193, 2**31-1):
                    cpu.mem_write(POS, struct.pack(">ii", x, y))
                    cpu.mem_write(OUT-2, b"\x75"*36)
                    call(cpu, entry["spawn"], OUT, GRID, POS, w*256+h, sret=True)
                    right, bottom = x+w*256, y+h*256
                    ok = w > 0 and h > 0 and x >= 0 and y >= 0 and right <= 16384 and bottom <= 12288
                    if solid is not None:
                        a, b = solid%4*4096, solid//4*4096
                        ok &= not (x < a+4096 and a < right and y < b+4096 and b < bottom)
                    raw = cpu.mem_read(OUT-2, 36)
                    case = (solid, w, h, x, y, ok, raw.hex())
                    assert raw[:2] == raw[-2:] == b"\x75"*2, case
                    if ok:
                        assert raw[2:34] == struct.pack(">IIHHiiiii", DATA, 12, 4, 3, x, y, w*256, h*256, 0), case
                    else:
                        assert raw[2:6] == bytes(4), case
                    total += 1
    print("placements", total)


def movement(folder):
    cpu, entry = load(folder/"libir68_2d.rlib", {"step": "8platform4Body4step"})
    total = 0

    def check(x, y, dx, dy, expected, cell=0, drop=False):
        nonlocal total
        cells = bytearray(36)
        cells[15:18] = bytes([cell, 16, 0])
        cpu.mem_write(DATA, bytes(cells))
        body = struct.pack(">IIHHiiiihh", DATA, 12, 4, 3, x, y, 4096, 4096, dx, dy)
        cpu.mem_write(OUT-2, b"\x75\x75"+body+b"\x75\x75")
        call(cpu, entry["step"], OUT, int(drop), limit=80000)
        raw = cpu.mem_read(OUT-2, 36)
        assert raw[:2] == raw[-2:] == b"\x75\x75"
        assert raw[2:14] == body[:12] and raw[22:30] == body[20:28]
        actual = (*struct.unpack(">ii8xhh", raw[14:34]), cpu.reg_read(D0) & 0xffffff)
        assert actual == expected, (cell, x, y, dx, dy, drop, actual, expected)
        total += 1

    # Une case de 16 pixels de côté sur une grille vide de 4 × 3.
    for x in (0, 1, 4095, 4096, 12288):
        for y in (0, 1, 4095, 4096, 8192):
            for dx in (-32768, -4096, -1, 0, 1, 4096, 32767):
                for dy in (-32768, -4096, -1, 0, 1, 4096, 32767):
                    a, b = max(0, min(12288, x+dx)), max(0, min(8192, y+dy))
                    wall, ceiling, ground = a != x+dx, y+dy < 0, b == 8192
                    flags = (wall << 16) | (ceiling << 8) | ground
                    check(x, y, dx, dy, (a, b, 0 if wall else dx,
                                          0 if ceiling or ground else dy, flags))

    # Case centrale solide, traversable par le dessous, puis pente montante.
    for dy in (1, 4096, 4097, 8193, 32767):
        for cell in (1, 2, 3):
            check(4096, 0, 0, dy, (4096, 0, 0, 0, 1), cell)
    check(4096, 0, 0, 4097, (4096, 4097, 0, 4097, 0), 2, True)
    check(0, 4096, 4096, 0, (0, 4096, 0, 0, 0x10000), 1)
    check(0, 4096, 4096, 0, (4096, 4096, 4096, 0, 0), 2)
    check(0, 4096, 4096, 0, (4096, 0, 4096, 0, 1), 3)
    print("déplacements", total)


def shuttles(folder):
    cpu, entry = load(folder/"libir68_2d.rlib", {"new": "8platform7Shuttle3new"})
    total = 0
    for axis in (0, 1):
        for start in (-(1 << 28), -10, 0, 23, 1 << 28):
            for end in (-(1 << 28), -11, 0, 23, 1 << 28, (1 << 28)+1):
                for speed in (0, 1, 123, 32767, 32768):
                    origin = [12, 19]
                    origin[axis] = start
                    cpu.mem_write(POS, struct.pack(">ii", *origin))
                    cpu.mem_write(OUT-2, b"\x75"*40)
                    call(cpu, entry["new"], OUT, POS, 5, axis, end, speed, sret=True)
                    raw = cpu.mem_read(OUT-2, 40)
                    assert raw[:2] == raw[-2:] == b"\x75"*2
                    if start != end and 0 < speed <= 32767 and end <= 1 << 28:
                        expected = struct.pack(">H8ih", 1, *origin, *origin, 1280, axis,
                                               min(start, end), max(start, end),
                                               speed if start < end else -speed)
                        assert raw[2:38] == expected, (start, end, speed, raw.hex())
                    else:
                        assert raw[2:4] == bytes(2)
                    total += 1
    print("navettes", total)


def paint(folder):
    cpu, entry = load(folder/"libir68_3d.rlib", {"paint": "4fill4Span5paint"})
    seed = bytes((i*37+83) & 255 for i in range(32004))
    total = 0
    for x, end in [(0, 320), (319, 320), (0, 1), (15, 17), (16, 32), (31, 306),
                   *((i, i+16+j) for i in range(16) for j in range(16))]:
        for color in range(16):
            y = (0, 1, 135, 199, 200, 65535)[total % 6]
            cpu.mem_write(POS, struct.pack(">HHBx", x, end, color))
            cpu.mem_write(DATA-2, seed)
            call(cpu, entry["paint"], POS, DATA, y, limit=30000)
            expected = bytearray(seed)
            if y < 200:
                for p in range(4):
                    for i in range(x, end):
                        k = 2+p*8000+40*y+i//8
                        bit = 128 >> (i%8)
                        expected[k] = (expected[k] & ~bit) | (bit if color >> p & 1 else 0)
            case = x, end, color, y
            assert cpu.reg_read(D0) & 1 == (y < 200), case
            assert cpu.mem_read(DATA-2, len(seed)) == expected, case
            total += 1
    print("segments", total)


def pairs(folder):
    cpu, entry = load(folder/"libir68_3d.rlib", {"draw": "6strips5Pairs4draw"})
    cpu.mem_write(POS, struct.pack(">I", DATA))
    seed = bytes((i*37+83) & 255 for i in range(16004))
    total = 0
    for x, right in [(0, 0), (0, 319), (15, 17), (16, 16), (319, 319),
                     (31, 300), (19, 17), (319, 320), (65535, 65535)]:
        for y in (0, 1, 7, 8, 199, 200, 65535):
            for color in (0, 1, 2, 3, 4, 255):
                cpu.mem_write(DATA-2, seed)
                call(cpu, entry["draw"], POS, x, right, y, color, limit=30000)
                expected = bytearray(seed)
                ok = x <= right < 320 and y < 200 and color < 4
                if ok:
                    for p in (0, 1):
                        for i in range(x, max(x+1, right)):
                            k = 2+640*(y//8)+2*(y%8)+32*(i//16)+16*p+(i%16)//8
                            bit = 128 >> (i%8)
                            expected[k] = (expected[k] & ~bit) | (bit if color >> p & 1 else 0)
                case = x, right, y, color
                assert cpu.reg_read(D0) & 1 == ok, case
                assert cpu.mem_read(DATA-2, len(seed)) == expected, case
                total += 1
    print("paires", total)


def reference(p):
    """Calcul direct de chaque intersection au centre du pixel, sans cumul."""
    x0, y0, x1, y1, x2, y2 = p
    if not (0 <= y0 < y1 < y2 <= 200 and all(0 <= x < 320 for x in p[::2])):
        return None

    def slope(dx, dy):
        q = abs(dx)*256//dy
        if dx < 0:
            q = -q
        if not -32768 <= q <= 32767:
            q = (abs(q)//4)*4*(-1 if q < 0 else 1)
        return q

    a, b, c = slope(x1-x0, y1-y0), slope(x2-x0, y2-y0), slope(x2-x1, y2-y1)
    bias = 256 if b > a else -256
    lower = 512*(x0-x1)+b*(2*(y1-y0)-1)+bias > -c
    words = [0]*2000
    for y in range(y0, y2):
        long = 512*x0+256+b*(2*(y-y0)+1)
        if y < y1:
            short = 512*x0+256+a*(2*(y-y0)+1)
            lo, hi = (short-256, long+256) if b > a else (long-256, short+256)
        else:
            short = 512*x1+256+c*(2*(y-y1)+1)
            lo, hi = (short-256, long+bias) if lower else (long+bias, short+256)
        left, end = lo//512, hi//512
        if not 0 <= end-left <= 320:
            continue
        end = max(left+1, end)
        if left < 0 or end > 320:
            return None
        for x in range(left, end):
            words[y*10+x//32] |= 1 << (x % 32)
    return struct.pack(">2000I", *words) if any(words) else None


def coverage(folder):
    cpu, entry = load(folder/"libir68_3d.rlib", {"cover": "8coverage8Coverage5cover",
                                               "hidden": "8coverage8Coverage6hidden"})
    cases = [(10, 4, 18, 12, 12, 24), (0, 0, 319, 1, 1, 200),
             (319, 0, 0, 1, 319, 200), (0, 0, 0, 1, 0, 2), (319, 0, 319, 1, 319, 2),
             (0, 0, 0, 0, 0, 0), (1, 0, 320, 1, 1, 2), (0, -1, 1, 1, 2, 2),
             (0, 0, 1, 1, 2, 201), (-32768, 0, 32767, 1, 0, 2)]
    rng = random.Random(68000)
    for _ in range(512):
        cases.append(tuple(n for y in sorted(rng.sample(range(201), 3))
                           for n in (rng.randrange(320), y)))
    valid = 0
    for p in cases:
        cpu.mem_write(POS, struct.pack(">6h", *p))
        expected = reference(p)
        valid += expected is not None
        blank = b"\x75\x75"+bytes(8000)+b"\x75\x75"
        cpu.mem_write(DATA-2, blank)
        for method in ("hidden", "cover", "hidden"):
            call(cpu, entry[method], DATA, POS, limit=500000)
            if method == "cover" and expected is not None:
                blank = blank[:2]+expected+blank[-2:]
            assert cpu.reg_read(D0) & 1 == any(blank[2:-2]), (p, method, "état")
            assert cpu.mem_read(DATA-2, 8004) == blank, (p, method, "pixels")
    print("triangles", len(cases), "dont acceptés", valid)


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or not __debug__:
        raise SystemExit("SER5 uniquement, avec les assertions activées")
    for test in (placement, movement, shuttles, paint, pairs, coverage):
        test(Path(sys.argv[1]))
