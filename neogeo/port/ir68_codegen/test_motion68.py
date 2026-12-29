"""Vérifier sur SER5 les refus du sélecteur d'interpolation."""
import unittest

import llvmlite.binding as llvm
from lower import Keep
from motion68 import recognize


PHASE = """define dso_local noundef zeroext i16 @view(i32 noundef %d) unnamed_addr #0 {
  %low = and i32 %d, 262143
  %p = mul i32 %low, 832
  %idx = lshr i32 %p, 18
  %v = trunc i32 %idx to i16
  ret i16 %v
}
attributes #0 = { nounwind }
"""

MIX = """  %a = sext i16 %lo to i32
  %b = sext i16 %hi to i32
  %delta = sub i32 %b, %a
  %product = mul i32 %delta, %weight
  %bias = add i32 %product, 128
  %shifted = lshr i32 %bias, 8
  %short = trunc i32 %shifted to i16
  %result = add i16 %short, %lo
  ret i16 %result
}
attributes #0 = { nounwind }
"""

BLEND = """define dso_local noundef signext i16 @view(i16 noundef signext %lo, i16 noundef signext %hi, i16 noundef zeroext %t) unnamed_addr #0 {
  %limited = tail call i16 @llvm.umin.i16(i16 %t, i16 256)
  %weight = zext i16 %limited to i32
""" + MIX + "declare i16 @llvm.umin.i16(i16, i16)\n"

SAMPLE = """define dso_local noundef signext i16 @view(ptr noalias nocapture noundef readonly align 2 dereferenceable(26) %table, i32 noundef %d) unnamed_addr #0 {
  %low = and i32 %d, 262143
  %p = mul i32 %low, 13
  %idx = lshr i32 %p, 18
  %following = add i32 %idx, 1
  %last = icmp eq i32 %following, 13
  %second = select i1 %last, i32 0, i32 %following
  %first_ptr = getelementptr inbounds i16, ptr %table, i32 %idx
  %lo = load i16, ptr %first_ptr, align 2
  %pos = lshr i32 %p, 10
  %second_ptr = getelementptr inbounds i16, ptr %table, i32 %second
  %hi = load i16, ptr %second_ptr, align 2
  %weight = and i32 %pos, 255
""" + MIX


def plan(ir):
    with llvm.create_context() as ctx, llvm.parse_assembly(ir, context=ctx) as m:
        m.verify()
        return recognize(m.get_function("view"))


class Motion(unittest.TestCase):
    def refusals(self, ir, substitutions):
        for old, new in substitutions:
            with self.subTest(old=old, new=new):
                self.assertIn(old, ir)
                self.assertRaises(Keep, plan, ir.replace(old, new))

    def test_distance(self):
        for n in (1, 13, 832, 16384):
            self.assertEqual(plan(PHASE.replace("832", str(n))), ("phase", n))
        self.refusals(PHASE, [("832", "0"), ("832", "16385"), ("262143", "65535"),
                              ("zeroext", "signext"), ("lshr", "ashr"), ("18", "17"),
                              ("mul i32 %low", "mul i32 %d"), ("dso_local", "dso_local fastcc"),
                              ("nounwind", "nounwind naked")])

    def test_fraction(self):
        ir = PHASE.replace("zeroext i16", "i32").replace("18", "10").replace(
            "  %v = trunc i32 %idx to i16\n  ret i16 %v", "  ret i32 %idx")
        self.assertEqual(plan(ir), ("phase_q8", 832))
        self.refusals(ir, [("10", "9"), ("ret i32 %idx", "ret i32 %p")])

    def test_clamp(self):
        self.assertEqual(plan(BLEND), ("blend", None))
        self.refusals(BLEND, [("256", "255"), ("llvm.umin", "llvm.smin"),
                              ("i16 %t,", "i16 %lo,"), ("zext", "sext"),
                              ("zeroext %t", "signext %t")])

    def test_rounding(self):
        for ir in (SAMPLE, BLEND):
            self.refusals(ir, [("128", "127"), ("sext", "zext"), ("%b, %a", "%a, %b"),
                               ("%bias, 8", "%bias, 7"), ("%short, %lo", "%short, %hi"),
                               ("%delta, %weight", "%delta, %a"), ("ret i16 %result", "ret i16 %lo")])

    def test_table(self):
        self.assertEqual(plan(SAMPLE), ("sample", 13))
        self.refusals(SAMPLE, [("26)", "24)"), ("icmp eq", "icmp ne"),
                               ("%following, 13", "%following, 12"), ("255", "127"),
                               ("%p, 10", "%p, 11"), ("%last, i32 0", "%last, i32 1"),
                               ("i32 %second\n", "i32 %idx\n"), ("inbounds i16", "inbounds i8"),
                               ("load i16", "load volatile i16"), ("align 2", "align 1"),
                               ("%second_ptr, align", "%first_ptr, align"),
                               ("ret i16", 'call void asm sideeffect "", ""()\n  ret i16')])


if __name__ == "__main__":
    unittest.main()
