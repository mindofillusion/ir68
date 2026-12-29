"""Vérifications des conversions i1 compilées, y compris l'adresse lue."""
from pathlib import Path
import socket
import struct
import sys

from unicorn import UC_HOOK_MEM_READ
from object51 import Object
from run_preload68 import call, function


def signed(x):
    return x - 65536 if x & 32768 else x


def pairs():
    edges = [0, 1, 2, 127, 128, 255, 256, 32767, 32768, 32769, 65534, 65535]
    for a in edges:
        for b in edges:
            yield a, b
    # Parcourir chaque mot avec un second opérande distinct et reproductible.
    for a in range(65536):
        yield a, (a * 40503 + 97) & 65535


def verify(path):
    obj = Object(path.read_bytes())
    names = ("other", "flag", "below", "is_free", "choose_word", "signs",
             "at_least", "at_most", "higher", "within", "greater", "reached")
    machines = {n: function(obj, r"\.text\." + n) for n in names}
    reads = []
    table = (0xabc1, 0xdef2)
    lookup = machines["choose_word"]
    lookup.mem_write(0x10000, struct.pack(">HH", *table) + b"\x55"*508)
    lookup.hook_add(UC_HOOK_MEM_READ, lambda cpu, access, addr, size, value, user:
                    reads.append((addr, size)), begin=0x10000, end=0x101ff)
    count = 0
    for a, b in pairs():
        x, y = signed(a), signed(b)
        plain = a, b
        extended = x & 0xffffffff, y & 0xffffffff
        reads.clear()
        for name, args, expected in (
                ("other", plain, a != b), ("flag", plain, bool(a & b)),
                ("below", extended, x < y), ("is_free", plain, 0 if a & b else 16),
                ("choose_word", (a, b, 0x10000), table[a < b]),
                ("signs", extended, 0xffffffff if x < y else 0),
                ("at_least", plain, a >= b), ("at_most", extended, x <= y),
                ("higher", plain, a > b), ("within", plain, a <= b),
                ("greater", extended, x > y), ("reached", extended, x >= y)):
            result = call(machines[name], *args)
            assert result == expected, (name, a, b, expected, result)
            count += 1
        assert reads == [(0x10000 + 2*(a < b), 2)], (a, b, reads)
    print(count, "appels conformes,", count // len(names), "adresses de lecture vérifiées")


if __name__ == "__main__":
    if socket.gethostname() != "ser5-infra" or "neo-atelier-temp" not in Path.cwd().parts:
        sys.exit("Exécution réservée au SSD temporaire de SER5")
    if not __debug__ or len(sys.argv) != 2:
        sys.exit("Utiliser python3 -B run_truth68.py bools.o")
    verify(Path(sys.argv[1]))
