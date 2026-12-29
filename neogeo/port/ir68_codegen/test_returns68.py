"""Régression du retour d'agrégat pour les fonctions internes du backend 68000."""
import unittest
from returns68 import aggregate_returns, VERSION

IR = """define internal fastcc void @read_pair(ptr noalias sret([8 x i8]) %out, i16 %x, i16 %y) {
  ret void
}
  call fastcc void @read_pair(ptr nonnull sret([8 x i8]) %p, i16 %x, i16 %y)
"""
POP = """  move.l (%sp), %a0
  adda.l #4, %sp
  move.l %a0, (%sp)
"""
ASM = """read_pair:
  suba.l #44, %sp
  movem.l %d2-%d7/%a2-%a4, (8,%sp)
  move.l %d1, %d4
  move.l %d0, %d3
  move.l %a0, %a2
  move.l %a2, %d0
  movem.l (8,%sp), %d2-%d7/%a2-%a4
  adda.l #44, %sp
""" + POP + """  rts
.Lfunc_end1:
caller:
  suba.l #32, %sp
  lea (24,%sp), %a0
  move.l %d2, %d1
  jsr read_pair
  adda.l #32, %sp
  rts
.Lfunc_end2:
""" + VERSION

class Returns(unittest.TestCase):
    def unchanged(self, asm=ASM, ir=IR):
        self.assertEqual(aggregate_returns(asm, ir), (asm, []))

    def test_balanced(self):
        fixed, sites = aggregate_returns(ASM, IR)
        self.assertEqual(fixed, ASM.replace(POP, ""))
        self.assertEqual([(obj["function"], obj["bytes"]) for obj in sites], [("read_pair", 8)])
        self.unchanged(fixed)

    def test_other_abi(self):
        self.unchanged(ir=IR.replace("fastcc ", ""))
        self.unchanged(ir=IR.replace("internal ", ""))
        self.unchanged(ir=IR.replace("i16", "i32"))
        self.unchanged(ASM.replace(VERSION, "other"))

    def test_local_area(self):
        self.unchanged(ASM.replace("(24,%sp)", "(26,%sp)"))
        self.unchanged(ASM.replace("lea", "suba.l #8, %sp\n  lea"))
        self.unchanged(ASM.replace("lea (24,%sp), %a0", "move.l %a2, -(%sp)"))

    def test_multiple_calls(self):
        self.unchanged(ASM + "\n  jsr read_pair\n")
        self.unchanged(ir=IR + "  call fastcc void @read_pair()\n")

    def test_tail(self):
        self.unchanged(ASM.replace("adda.l #44", "adda.l #42"))
        self.unchanged(ASM.replace("move.l %a2, %d0", "move.l %a3, %d0"))
        self.unchanged(ASM.replace("  rts", "  rts\n  rts"))
        self.unchanged(ASM.replace(POP, POP.replace("#4", "#8")))

if __name__ == "__main__":
    unittest.main()

