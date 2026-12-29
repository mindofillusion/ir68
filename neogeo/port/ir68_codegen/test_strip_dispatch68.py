"""Vérification des longueurs et de la disposition des sauts MC68000."""
import re
import unittest

from strip_dispatch68 import inline_tail, paired_rows, word_tail


class Dispatch(unittest.TestCase):
    def test_inline(self):
        for size in (2, 4, 6, 8, 12, 16):
            for count in range(2, 122, 2):
                if (count - 1) * size > 255:
                    break
                load, jump, data = inline_tail(count, size).splitlines()
                offset, base = [int(re.search(r"(\d+)\(", s)[1]) for s in (load, jump)]
                table = bytes(map(int, data.split()[1].split(",")))
                self.assertEqual(len(table), count)
                for n in range(1, count + 1):
                    pc = 2 + offset - n
                    self.assertTrue(8 <= pc < 8 + count)
                    self.assertEqual(6 + base + table[pc - 8], 8 + count + size * (count - n))

    def test_external(self):
        for count, stride in [(1, 2), (84, 6), (76, 8), (16384, 2)]:
            data, code = word_tail(count, stride, "offsets")
            self.assertTrue(data.endswith("\n.Loffsets:"))
            self.assertIn(".Loffsets(%pc,%d2.w)", code)
            table = list(map(int, data.splitlines()[0].split()[1].split(",")))
            self.assertEqual(len(table), count)
            for n in range(1, count + 1):
                self.assertEqual(table[-n], (count - n) * stride)

    def test_domains(self):
        for args in [(0, 6), (3, 6), (122, 2), (44, 6), (2, 3), (2, 0)]:
            with self.assertRaises(ValueError):
                inline_tail(*args)
        for args in [(16385, 2, "ok"), (4097, 8, "ok"), (4, 6, "x:\n")]:
            with self.assertRaises(ValueError):
                word_tail(*args)
        with self.assertRaises(TypeError):
            inline_tail(4.0, 2)

    def test_paired(self):
        self.assertEqual(paired_rows(42), paired_rows(1) * 42)
        self.assertEqual(len(paired_rows(1).splitlines()), 4)
        for count in (0, -1, 2731):
            with self.assertRaises(ValueError):
                paired_rows(count)
