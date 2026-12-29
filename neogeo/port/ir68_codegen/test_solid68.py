import struct
import unittest

from section114o import face_table
from solid114n import source


FACES = [(0,1,5,4), (1,2,6,5), (2,3,7,6), (3,0,4,7), (3,2,1,0), (4,5,6,7)]


def words(faces):
    return [4*k for row in faces for k in (*row, row[0])]


class Solids(unittest.TestCase):
    def test_table(self):
        for faces in [FACES, FACES[::-1], [t[::-1] for t in FACES]]:
            order = words(faces)
            vertices, slots = [[int(v) for v in row.split()[-1].split(',')]
                               for row in face_table(order).splitlines()]
            self.assertEqual(vertices, [x*3//2 for x in order])
            self.assertEqual(len(slots), 30)
            # Les 256 classifications possibles des huit coins.
            for inside in range(256):
                saved = {}
                for i, offset in enumerate(slots):
                    if i % 5 == 4:
                        self.assertEqual(offset, 0)
                        continue
                    a, b = sorted((order[i]//4, order[i+1]//4))
                    if ((inside >> a) ^ (inside >> b)) & 1:
                        if offset < 0:
                            self.assertTrue(-736 <= offset <= -404 and offset % 4 == 0)
                            self.assertNotIn(offset, saved)
                            saved[offset] = a, b
                        else:
                            self.assertEqual(saved.pop(-offset), (a, b))
                self.assertFalse(saved)

    def test_domain_and_scale(self):
        data = struct.pack('>30H', *words(FACES))
        for fast in (True, False):
            for fine in (True, False):
                asm = source(data, fast, fine=fine)
                shift = 3 if fine else 4
                self.assertIn(f'cmpi.w #{32767 >> shift},d5', asm)
                self.assertIn(f'asr.w #{shift},d0', asm.split('wide:')[1])
                self.assertEqual(asm.count('dda:'), int(fast))
                self.assertNotIn('@', asm)

    def test_malformed(self):
        for bad in [words(FACES)[:-1], [0]*30, [32]+words(FACES)[1:],
                    [1]+words(FACES)[1:], words(FACES)[:-1]+[28]]:
            with self.assertRaises(ValueError):
                face_table(bad)
            with self.assertRaises(ValueError):
                source(struct.pack('>'+str(len(bad))+'H', *bad), True)
