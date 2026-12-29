import unittest

from plane_uv68 import macros, sample


class UV64(unittest.TestCase):
    def test_expansion(self):
        code = macros()
        self.assertEqual(code.count(".endm"), 5)
        self.assertIn(" .macro ir68_uv64_origin", code)
        for mirror in (False, True):
            for depth in (False, True):
                body = sample(mirror, depth)
                self.assertIn(f".macro ir68_uv64_{int(mirror)}{int(depth)}\n{body} .endm", code)
                self.assertEqual(body.count("(%a3)+"), 1)
                self.assertEqual(body.count("(%a0)+"), 1)
                self.assertEqual(body.count("%a5"), int(depth))
                self.assertEqual(body.count("%a2"), int(depth))
                self.assertEqual(body.count("add.w %d0,%d1"), int(mirror))
                self.assertEqual(body.count("and.w %d3,%d1"), 2)
                self.assertLess(body.index("add.w %d4"), body.rindex("and.w %d3"))
