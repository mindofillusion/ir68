import unittest
from scb_pairs68 import emit_pairs


class Pairs(unittest.TestCase):
    def test_domain(self):
        for args in ((0,), (129,), (1,0), (1,33), (40,14,82), (40,14,85),
                     (40,14,32770), (40,14,128,0x10ffee), (40,14,128,0x100001)):
            with self.assertRaises(ValueError):
                emit_pairs(*args)
        with self.assertRaises(TypeError):
            emit_pairs(40.0)

    def test_offsets(self):
        for rows in range(1,33):
            for pitch in (6*rows,6*rows+42,32768):
                s=emit_pairs(2,rows,pitch)
                self.assertEqual(s.count(f".rept {rows}\n"),2)
                self.assertEqual(s.count(f"lea {pitch-6*rows}(%a0),%a0"),2)
                self.assertIn(f"tst.b {pitch-1}(%a0)",s)
                self.assertIn(f"tst.b {pitch-2}(%a0)",s)
                self.assertIn("moveq #1,%d6",s)

    def test_hue(self):
        for a in range(16):
            for b in range(16):
                for left in (0,1):
                    for right in (0,1):
                        old=(a*left<<4)+b*right
                        new=((a<<4)&240)<<4 if left else 0
                        if right:new|=(b<<12)&0xf000
                        self.assertEqual(((new>>4)&240)|(new>>12),old)


if __name__=="__main__":
    unittest.main()

