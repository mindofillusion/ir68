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

    def test_stream(self):
        for rows in range(1, 33):
            for pitch in (6*rows, 128+6*rows, 32768):
                batch = emit_pairs(1, rows, pitch)
                one = emit_pairs(1, rows, pitch, stream=True)
                self.assertIn("move.w #0xf000,%d6", one)
                self.assertIn("and.w %d6,%d3", one)
                self.assertNotIn("0x300001", one)
                self.assertNotIn("dbra", one)
                # Même cœur de lecture, de fusion des teintes et d'écriture.
                expected = batch[:batch.rindex(" .endr") + len(" .endr")]
                expected = expected.replace("moveq #0,%d6", "move.w #0xf000,%d6")
                expected = expected.replace("and.w #0xf000,%d3", "and.w %d6,%d3")
                expected = expected.replace(" move.b %d0,0x300001\n", "")
                self.assertEqual(expected, one.rstrip())
        with self.assertRaises(ValueError):
            emit_pairs(2, stream=True)
        with self.assertRaises(TypeError):
            emit_pairs(1, stream=1)

    def test_sparse(self):
        for stream in (False, True):
            code = emit_pairs(1, stream=stream, sparse=True)
            self.assertLess(code.index("and.w %d5,%d2"), code.index("tst.b 127(%a0)"))
            mask = "%d6" if stream else "#0xf000"
            self.assertLess(code.index(f"and.w {mask},%d3"), code.index("tst.b 126(%a0)"))
        with self.assertRaises(TypeError):
            emit_pairs(sparse=0)
        for word in range(65536):
            for right in (0, 1, 16, 255):
                low = word & 0xf0
                high = word & 0xf000
                first = low << 4 if low and right else 0
                second = high if high and right else 0
                self.assertEqual(first, ((word << 4) & 0xf00) if right else 0)
                self.assertEqual(second, (word & 0xf000) if right else 0)

    def test_packed(self):
        with self.assertRaises(ValueError):
            emit_pairs(1, packed=True)
        with self.assertRaises(TypeError):
            emit_pairs(1, stream=True, packed=1)
        for sparse in (True, False):
            for rows in range(1, 33):
                scratch = 0x110000 - 2*max(1, rows-3)
                code = emit_pairs(1, rows, 6*rows, scratch, stream=True,
                                  sparse=sparse, packed=True)
                self.assertIn("move.w %a6,-2(%a1)", code)
                self.assertNotIn("movea.w %d2,%a6", code)
                self.assertEqual(code.count("and.w %d7,%d1"), 2)
                self.assertIn(r"or.w (\src)+,%d1", code)
                self.assertIn("or.w (%a0)+,%d1", code)
                if rows > 3:
                    with self.assertRaises(ValueError):
                        emit_pairs(1, rows, 6*rows, scratch+2,
                                   stream=True, packed=True)

    def test_packed_words(self):
        # Toutes les luminances de tête et tous les mots médians canoniques.
        for first in range(16):
            top = ((first & 12) << 6) | (first & 3)
            for middle in range(65536):
                if middle & 0x0c0c:
                    continue
                want = (top << 2) | (middle & 0x0303)
                self.assertEqual(((top << 2) | middle) & 0x0f0f, want)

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

