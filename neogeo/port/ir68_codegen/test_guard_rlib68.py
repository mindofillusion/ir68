"""Exemples synthétiques des transformations ELF du profil de rendu."""
import unittest

from audit68 import findings
from guard_rlib68 import rewrite


class Guard(unittest.TestCase):
    def test_decide_then_copy(self):
        code = [(0, "subl", "%d1,%d0"), (2, "movel", "%d3,%d2"),
                (4, "bcss", "0 <start>"), (6, "rts", "")]
        data = bytes.fromhex("9081 2403 65fa 4e75")
        out, offsets, copied, delta = rewrite(code, data, list(findings(code)))
        self.assertEqual(out, bytes.fromhex("9081 6504 2403 6006 2403 6000 fff4 4e75"))
        self.assertEqual((offsets[6], copied, delta), (14, {2, 4}, 0))

    def test_frame(self):
        code = [(0, "subal", "#12,%sp"), (6, "moveml", "%d0,%sp@(2)"),
                (12, "moveml", "%d1,%sp@(4)"), (18, "movel", "%sp@(16),%d1"),
                (22, "moveml", "%sp@(2),%d0"), (28, "addal", "#12,%sp"), (34, "rts", "")]
        data = bytes.fromhex("9ffc0000000c 48ef00010002 48ef00020004 222f0010 4cef00010002 dffc0000000c 4e75")
        out, _, _, delta = rewrite(code, data, list(findings(code)))
        self.assertEqual(delta, 4)
        self.assertEqual(out, bytes.fromhex(
            "9ffc00000010 48ef0001000c 48ef00020004 222f0014 4cef0001000c dffc00000010 4e75"))

    def test_refuse_internal_branch(self):
        code = [(0, "subl", "%d1,%d0"), (2, "movel", "%d3,%d2"),
                (4, "bcss", "2 <copy>"), (6, "rts", "")]
        data = bytes.fromhex("9081 2403 65fc 4e75")
        self.assertEqual(list(findings(code)), [])
        with self.assertRaisesRegex(ValueError, "Saut dans une copie"):
            rewrite(code, data, [{"pc": 4, "producer": 0}])


if __name__ == "__main__":
    unittest.main()
