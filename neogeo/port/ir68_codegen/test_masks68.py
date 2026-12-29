"""Contrats de la sélection des masques pour le banc SER5."""
import unittest

import llvmlite.binding as llvm

from lower import Keep
from masks68 import recognize, lower_mask


def module(body, args=1):
    params = ", ".join("i16 noundef zeroext %" + x for x in "ab"[:args])
    return f"""
declare i16 @llvm.cttz.i16(i16, i1 immarg)
declare i16 @llvm.ctlz.i16(i16, i1 immarg)
declare i16 @llvm.ctpop.i16(i16)
declare i16 @other(i16)
define dso_local noundef zeroext i16 @unknown({params}) {{
entry:
  {body}
  ret i16 %out
}}
"""


def select(source, obj=None):
    with llvm.create_context() as ctx, llvm.parse_assembly(source, context=ctx) as m:
        m.verify()
        f = m.get_function("unknown")
        return recognize(f) if obj is None else lower_mask(f, obj)


FIRST = "%out = tail call i16 @llvm.cttz.i16(i16 %a, i1 false)"
COUNT = "%out = call i16 @llvm.ctpop.i16(i16 %a)"
LOW = "%v = sub i16 0, %a\n  %out = and i16 %v, %a"
DROP = "%v = add i16 %a, -1\n  %out = and i16 %a, %v"
ADDED = "%v = xor i16 %a, -1\n  %out = and i16 %b, %v"
DISTANCE = "%v = xor i16 %b, %a\n  " + COUNT.replace("%a", "%v")


class Masks(unittest.TestCase):
    def test_scans_and_count(self):
        for op, kind in [(FIRST, "first"), (FIRST.replace("cttz", "ctlz"), "leading"),
                         (COUNT, "count")]:
            self.assertEqual(select(module(op)), kind)

    def test_bits(self):
        self.assertEqual(select(module(LOW)), "lowest")
        self.assertEqual(select(module(DROP)), "without-lowest")
        self.assertEqual(select(module(ADDED, 2)), "added")
        self.assertEqual(select(module(DISTANCE, 2)), "distance")

    def test_wrong_convention(self):
        for source in [module(FIRST).replace("dso_local", "fastcc"),
                       module(COUNT).replace("zeroext", "signext", 1),
                       module(COUNT).replace("zeroext %a", "signext %a"),
                       module(COUNT, 2)]:
            with self.subTest(source=source), self.assertRaises(Keep):
                select(source)

    def test_wrong_call(self):
        for body in [FIRST.replace("false", "true"), COUNT.replace("llvm.ctpop.i16", "other"),
                     "%ignored = call i16 @other(i16 %a)\n  " + COUNT]:
            with self.subTest(body=body), self.assertRaises(Keep):
                select(module(body))

    def test_wrong_operands(self):
        for body, n in [(LOW.replace("0, %a", "1, %a"), 1),
                        (LOW.replace("sub i16", "sub nsw i16"), 1),
                        (DROP.replace("-1", "1"), 1),
                        (DROP.replace("and", "or"), 1),
                        (ADDED.replace("-1", "255"), 2),
                        (ADDED.replace("and i16 %b", "and i16 %a"), 2),
                        (DISTANCE.replace("xor", "add"), 2),
                        (DISTANCE.replace("i16 %v)", "i16 %b)"), 2)]:
            with self.subTest(body=body), self.assertRaises(Keep):
                select(module(body, n))
        with self.assertRaises(Keep):
            select(module(LOW).replace("ret i16 %out", "ret i16 %v"))

    def test_relocation(self):
        class Elf:
            names = ["", ".text.unknown"]
            sh = []

        for kind in (4, 9):
            Elf.sh = [(0, kind, 0, 0, 0, 0, 0, 1)]
            with self.assertRaises(Keep):
                select(module(COUNT), Elf)
