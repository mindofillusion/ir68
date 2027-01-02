import unittest

from tile_stream68 import emit, emit_runs


class StreamTest(unittest.TestCase):
    def test_map(self):
        for rows in (2, 3, 9, 32):
            code = emit(rows, "map", columns=21)
            self.assertEqual(code.count("(%a0)+,(2,%a1)"), rows)
            self.assertEqual(code.count("%d0,(2,%a1)"), rows)
            self.assertIn("move.w #20,%d2", code)
            self.assertIn("add.w #64,%d1", code)

    def test_constant_and_pitch(self):
        self.assertIn("#1536,(2,%a1)", emit(9, "c", columns=5, attribute=1536))
        code = emit(5, "s", pitch=7)
        self.assertEqual(code.count("addq.w #1,%d0"), 5)
        self.assertIn("add.w #2,%d0", code)
        self.assertIn("beq .Lstream_s_done", code)
        self.assertIn("%d4,(2,%a1)", emit(2, "p", pitch=2, palette_step=(164,197,33)))

    def test_stack_pitch(self):
        for rows in (1, 4, 7, 32):
            code = emit(rows, "sky", stack_pitch=True)
            self.assertIn("move.w (18,%sp),%d4", code)
            self.assertIn(f"sub.w #{rows-1},%d4", code)
            self.assertEqual(code.count("addq.w #1,%d0"), rows-1)
            self.assertEqual(code.count("add.w %d4,%d0"), 1)
            self.assertEqual(code.count("(2,%a1)"), 2*rows)
            self.assertLess(code.index("beq "), code.index("(18,%sp)"))
        for kw in (dict(columns=21), dict(pitch=7), dict(attribute=6),
                   dict(palette_step=(164,197,33))):
            with self.assertRaises(ValueError):
                emit(4, "sky", stack_pitch=True, **kw)

    def test_ranges(self):
        code = emit_runs(0x8200, [(0,1),(21,22),(63,31)])
        self.assertEqual(code.count("(%a0)+,(%a1)"), 54)
        self.assertEqual(code.count("adda.w #40,%a0"), 2)
        self.assertEqual(code.count("(-2,%a1)"), 3)

    def test_invalid(self):
        for rows in (0, 33, True):
            with self.assertRaises(ValueError):
                emit(rows, "m", columns=1)
        for kw in (dict(columns=0),dict(columns=382),dict(columns=2,pitch=2),
                   dict(columns=1,attribute=65536),dict(pitch=1),
                   dict(pitch=2,palette_step=(0,254,3))):
            with self.assertRaises(ValueError):
                emit(2, "m", **kw)
        for runs in ([], [(1,0)], [(1,2),(2,1)], [(380,2)]):
            with self.assertRaises(ValueError):
                emit_runs(0x8200, runs)


if __name__ == "__main__":
    unittest.main()
