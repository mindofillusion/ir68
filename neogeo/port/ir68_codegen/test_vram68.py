import unittest
from vram68 import audit

class Port(unittest.TestCase):
    def trace(self,*seq):
        return audit(f"{i*2:04x}: {ins}" for i,ins in enumerate(seq))

    def test_direct(self):
        r=self.trace('lea 3c0000,%a0','lea %a0@(2),%a1','movew %a3@+,%a1@','movew %d2,%a1@')
        self.assertEqual((r['sites'],len(r['risques'])),(2,1))

    def test_displacement(self):
        r=self.trace('lea 3c0000,%a0','lea %a0@(2),%a1','movew %a3@+,%a1@','movew %d2,%a0@(2)')
        self.assertEqual((r['sites'],r['risques']),(2,[]))

    def test_delay(self):
        for op in ('nop','addqw #1,%d0','swap %d1','lslw #4,%d0'):
            r=self.trace('lea 3c0002,%fp','movew %d5,%fp@(-2)',op,'movew %d1,%fp@')
            self.assertEqual((r['sites'],r['risques']),(1,[]))

    def test_absolute(self):
        r=self.trace('movew #1,0x3c0002','movew %d0,3c0002','movew %d3,401ffe')
        self.assertEqual((r['sites'],r['risques']),(2,[]))

    def test_width(self):
        self.assertTrue(self.trace('movel %d0,3c0002')['risques'])

    def test_clear(self):
        for op in ('clrb', 'clrw', 'clrl'):
            with self.subTest(op=op):
                r = self.trace('lea 3c0002,%a0', op + ' %a0@')
                self.assertEqual((r['sites'], len(r['risques'])), (1, 1))

    def test_reset(self):
        r = audit(['0000: movew %d1,3c0002', '0002 <autre>:',
                   '0002: lea 3c0002,%a0', '0004: movew %d0,%a0@',
                   '0006: bsr 1000', '0008: movew %d0,%a0@'])
        self.assertEqual((r['sites'], r['risques']), (2, []))

    def test_different_address(self):
        r=self.trace('moveal #3932162,%a1','movew %d1,%a1@','lea 100400,%a1','movew %d1,%a1@')
        self.assertEqual(r['sites'],1)

if __name__=='__main__':unittest.main()
