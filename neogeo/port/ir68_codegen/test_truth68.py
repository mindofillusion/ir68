"""Correspondance du code machine et du graphe LLVM des conversions numériques."""
import unittest

from bool68 import VERSION
from truth68 import numeric_truth


IR = """target triple = "m68k-unknown-linux-gnu"
define i16 @word(i16 %a, i16 %b) {
  %c = icmp ult i16 %a, %b
  %n = zext i1 %c to i16
  ret i16 %n
}
"""
ASM = """word:
 move.w (6,%sp), %d0
 sub.w (10,%sp), %d0
 scs %d0
 and.l #255, %d0
 rts
.Lfunc_end0:
.ident """ + VERSION
TABLE = IR.replace("i16 %b)", "i16 %b, ptr %p)").replace("to i16", """to i32
  %addr = getelementptr inbounds i16, ptr %p, i32 %n
  %v = load i16, ptr %addr, align 2""").replace("ret i16 %n", "ret i16 %v")
LOOKUP = ASM.replace(" rts", """ lsl.l #1, %d0
 move.l (12,%sp), %a0
 move.w (0,%a0,%d0), %d0
 and.l #65535, %d0
 rts""")


class NumericTruth(unittest.TestCase):
    def accept(self, asm, ir, kind="zext", value=1):
        fixed, sites = numeric_truth(asm, ir)
        self.assertEqual(fixed, asm.replace("#255", "#1"))
        self.assertEqual(sites, [dict(function="word", register="%d0", line=5,
                                      kind=kind, value=value)])
        self.assertEqual(numeric_truth(fixed, ir), (fixed, []))

    def reject(self, asm, ir):
        self.assertEqual(numeric_truth(asm, ir), (asm, []))

    def test_numeric(self):
        for result in ("i8", "i16", "i32"):
            ir = IR.replace("define i16", "define "+result).replace("ret i16", "ret "+result)
            self.accept(ASM, ir.replace("to i16", "to "+result))
        self.reject(ASM, IR.replace("zext", "sext"))
        raw = IR.replace("define i16", "define i1").replace("ret i16 %n", "ret i1 %c")
        self.reject(ASM, raw)
        self.reject(ASM, IR.replace("ret i16 %n", "ret i16 %a"))
        self.reject(ASM, IR.replace("zext", "sext") + IR.split("\n", 1)[1].replace("@word", "@positive"))

    def test_inputs(self):
        for before, after in (("ult", "slt"), ("%a, %b", "%b, %a"),
                              ("%a, %b", "%a, 0"), ("@word", "@x"),
                              ("m68k", "arm"), ("i1 %c", "i1 true"),
                              ("ret i16", "br label %next\nnext:\n  ret i16"),
                              ("ret i16", 'call void asm sideeffect "", ""()\n  ret i16')):
            self.reject(ASM, IR.replace(before, after))

    def test_assembly(self):
        for before, after in ((VERSION, "autre"), ("scs", "slt"), ("6,", "10,"),
                              ("and.l", "and.b"), ("scs %d0", "scs %d1"), ("#255", "#7"),
                              ("and.l", "scs %d0\n and.l"), ("rts", "neg.l %d0\n rts")):
            self.reject(ASM.replace(before, after), IR)

    def test_power(self):
        ir = IR.replace("zext i1 %c to i16", "select i1 %c, i16 8, i16 0")
        asm = ASM.replace(" rts", " lsl.l #3, %d0\n rts")
        self.accept(asm, ir, "select_bit", 8)
        for before, after in (("16 8", "16 7"), ("16 8", "16 4"), ("16 0", "16 1"),
                              ("16 8", "16 %a"), ("16 8, i16 0", "16 0, i16 8")):
            self.reject(asm, ir.replace(before, after))

    def test_lookup(self):
        self.accept(LOOKUP, TABLE, "index_word")
        for before, after in (("i32 %n", "i32 0"), ("inbounds i16", "inbounds i8"),
                              ("ptr %addr", "ptr %p"), ("load i16", "load volatile i16"),
                              ("align 2", "align 1"), ("zext", "sext")):
            self.reject(LOOKUP, TABLE.replace(before, after))
        for before, after in (("12,", "8,"), ("#1,", "#2,"), ("%a0,", "%a1,"),
                              ("#65535", "#255")):
            self.reject(LOOKUP.replace(before, after), TABLE)


if __name__ == "__main__":
    unittest.main()
