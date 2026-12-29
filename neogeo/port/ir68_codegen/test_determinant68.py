"""Vérification du calcul et des limites du générateur de déterminants."""

import random
import unittest

from determinant68 import determinant68


def evaluate(code, rx, ry):
    """Petit interpréteur indépendant du sous-ensemble émis."""
    registers = {"-6(%a6)": rx, "2(%a6)": ry}
    for line in code.splitlines():
        instruction, operands = line.split()
        op, size = instruction.split(".")
        items = operands.split(",")
        target = items[-1]
        left = items[0]
        x = int(left[1:]) if left.startswith("#") else registers[left]
        if op in ("move", "ext"):
            value = x
        elif op == "neg":
            value = -x
        elif op == "muls":
            value = registers[target] * x
            size = "l"
        elif op == "lsl":
            assert 1 <= x <= 8
            value = registers[target] << x
        elif op in ("add", "sub"):
            value = registers[target] + (x if op == "add" else -x)
        else:
            raise AssertionError(instruction)
        bits = {"w": 16, "l": 32}[size]
        half = 1 << (bits - 1)
        registers[target] = (value + half) % (2 * half) - half
    return registers["%d1"]


def generate(a, b, limit):
    return determinant68(a, b, x_offset=-6, y_offset=2, ray_limit=limit)


class DeterminantTest(unittest.TestCase):
    def test_exact(self):
        rng = random.Random(6819)
        for limit in (1, 362, 8191, 8192, 16384, 32767):
            cases = [(a, b) for a in range(-5, 6) for b in range(-5, 6) if a or b]
            cases.extend([(0, -32767), (32767, 32767), (512, -768), (-1024, 256)])
            cases.extend((rng.randint(-32767, 32767), rng.randint(1, 32767))
                         for _ in range(32))
            for a, b in cases:
                code = generate(a, b, limit)
                rays = [(0, 0), (limit, 0), (-limit, 0), (0, limit), (0, -limit)]
                while len(rays) < 10:
                    x = rng.randint(-limit, limit)
                    y = rng.randint(-limit, limit)
                    if x*x + y*y <= limit*limit:
                        rays.append((x, y))
                for x, y in rays:
                    self.assertEqual(evaluate(code, x, y), a*y - b*x,
                                     (a, b, x, y, limit, code))

    def test_specialization(self):
        self.assertNotIn("muls", generate(192, -64, 4096))
        self.assertIn("muls", generate(3, -1, 24000))
        self.assertIn("lsl.l #8", generate(-256, 256, 2000))

    def test_invalid(self):
        for args in [(0, 0, 1), (-32768, 0, 12), (1, 0, 32768), (1, 1, 0)]:
            with self.assertRaises(ValueError):
                generate(*args)
        for offset in (-32770, 1, 32768):
            with self.assertRaises(ValueError):
                determinant68(1, 0, x_offset=offset, y_offset=0, ray_limit=1)
        with self.assertRaises(TypeError):
            generate(False, 1, 1)
