"""Tests unitaires de la sélection, indépendants du kit d'assemblage."""
import unittest
import llvmlite.binding as llvm
from lower import Keep
from products68 import metrics, schedule, select


def pick(expr, enabled=True, signed=True):
    attr = 'signext' if signed else 'zeroext'
    text = f"""
    define dso_local i32 @k(i16 noundef {attr} %x, i16 noundef signext %y, i16 noundef signext %z) {{
        %a = sext i16 %x to i32
        %b = sext i16 %y to i32
        %c = sext i16 %z to i32
        {expr}
        ret i32 %p
    }}
    """
    with llvm.parse_assembly(text) as mod:
        mod.verify()
        return select(mod.get_function("k"), enabled)


class Products(unittest.TestCase):
    def test_square(self):
        code, raw, stats = pick('%p = mul i32 %a, %a')
        self.assertEqual(raw.hex(), '302f0006c1c04e75')
        self.assertEqual(code[1], 'muls.w d0,d0')
        self.assertEqual(stats['plain']['argument_reads'], 2)
        self.assertEqual(stats['selected']['argument_reads'], 1)
        self.assertEqual(stats['selected']['cycles_min'], 66)
        self.assertEqual(stats['selected']['cycles_max'], 98)

    def test_difference(self):
        expr = '%sum = add i32 %b, %a\n%delta = sub i32 %a, %b\n%p = mul i32 %sum, %delta'
        ops, _, _ = pick(expr)
        self.assertEqual(ops, ['move.w 6(sp),d0','muls.w d0,d0',
                               'move.w 10(sp),d1','muls.w d1,d1','sub.l d1,d0','rts'])
        with self.assertRaises(Keep):
            pick(expr, False)

    def test_shared_factor(self):
        ops, _, info = pick('%d = sub i32 %a, %b\n%p = mul i32 %c, %d')
        self.assertEqual(info['selected']['argument_reads'], 3)
        self.assertEqual(ops[-2], 'sub.l d1,d0')
        self.assertLess(info['selected']['cycles_max'], info['plain']['cycles_max'])

    def test_legacy(self):
        code, _, stats = pick('%p = mul i32 %a, %a', False)
        self.assertEqual(code[1], 'muls.w 6(sp),d0')
        self.assertEqual(stats['selected'], stats['plain'])

    def test_refusals(self):
        with self.assertRaises(Keep):
            pick('%p = mul i32 %a, %b', signed=False)
        for expr in ['%p = mul i32 %a, 32768',
                     '%d = add i32 %a, %b\n%p = mul i32 %d, %d',
                     '%d = mul i32 %a, %b\n%p = lshr i32 %d, 16',
                     '%d = mul i32 %a, %b\n%p = ashr i32 %d, %c']:
            with self.subTest(expr=expr), self.assertRaises(Keep):
                pick(expr)
        with self.assertRaises(Keep):
            metrics(['nop'])

    def test_shifts(self):
        for short in (False, True):
            for count in range(32):
                code, _ = schedule([(6,10,1)], count, short)
                binary, stats = metrics(code)
                self.assertEqual(len(binary), stats['bytes'])
                self.assertEqual(stats['cycles_max']-stats['cycles_min'], 32)
                self.assertEqual(stats['registers'], ['d0'])
        code, _ = schedule([(6,10,1)], 16, False)
        self.assertEqual(code[-3:], ['swap d0','ext.l d0','rts'])


if __name__ == '__main__':
    unittest.main()
