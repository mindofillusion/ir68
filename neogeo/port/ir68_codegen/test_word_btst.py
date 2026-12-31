"""LLVM 19 variable-index bit test on big-endian m68k."""
import unittest
from width68 import word_btst


ASM = """test_bit:
 move.w (6,%sp), %d0
 and.w #15, %d0
 and.l #65535, %d0
 move.l $107004, %d1
 btst %d0, %d1
 beq .LBB0_2
 move.w #610, $107008
.LBB0_2:
 rts
.Lfunc_end0:
"""
IR = """define dso_local void @test_bit(i32 noundef %i) unnamed_addr #0 {
  %0 = load volatile i16, ptr inttoptr (i32 1077252 to ptr), align 4
  %1 = trunc i32 %i to i16
  %2 = and i16 %1, 15
  %_5 = shl nuw i16 1, %2
  %_2 = and i16 %0, %_5
  %3 = icmp eq i16 %_2, 0
  br i1 %3, label %bb5, label %bb2
bb2:
  store volatile i16 610, ptr inttoptr (i32 1077256 to ptr), align 8
  br label %bb5
bb5:
  ret void
}
"""


class BitTests(unittest.TestCase):
    def test_exact_width_and_idempotence(self):
        for asm in (ASM, ASM.replace("and.w #15, %d0\n and.l #65535", "and.l #15"),
                    ASM.replace("beq", "bne").replace("%d0", "%d7")):
            fixed, changes = word_btst(asm, IR)
            self.assertEqual(changes, [["test_bit", "0x107004"]])
            self.assertEqual(fixed, asm.replace("move.l $107004", "move.w $107004"))
            self.assertEqual(word_btst(fixed, IR), (fixed, []))

    def test_other_address_and_scope(self):
        other = ASM.replace("test_bit", "other").replace(".Lfunc_end0", ".Lfunc_end1")
        self.assertEqual(word_btst(other+ASM, IR)[0], other+ASM.replace("move.l", "move.w"))
        asm = ASM.replace("$107004", "$10a0f0")
        self.assertEqual(word_btst(asm, IR.replace("1077252", str(0x10a0f0)))[1],
                         [["test_bit", "0x10a0f0"]])

    def test_reject_ambiguous_ir(self):
        for old, new in [
            ("i16,", "i32,"), ("volatile ", ""), ("1077252", "1077256"),
            ("align 4", "align 2"), ("and i16 %1, 15", "and i16 %1, 31"),
            ("%0, %_5", "%1, %_5"), ("br i1 %3", "br i1 %4"),
            ("ret void", "%x = zext i16 %0 to i32\n ret void"),
            ("ret void", "call void asm sideeffect \"\", \"\"()\n ret void"),
            ("1077256", "1077252"), ("test_bit", "other"),
        ]:
            with self.subTest(old=old, new=new):
                self.assertEqual(word_btst(ASM, IR.replace(old, new)), (ASM, []))

    def test_reject_ambiguous_assembly(self):
        for old, new in [
            ("#15,", "#31,"), ("#65535", "#65534"), ("%d1", "%d0"),
            ("btst %d0", "btst %d2"), ("btst %d0", "btst #3"),
            ("btst %d0, %d1", "btst %d0, %d2"), ("beq", "bmi"),
            ("btst", "add.l #1, %d1\n btst"), ("$107008", "$107004"),
            ("$107004", "(%a0)"), ("move.l", "move.w"),
        ]:
            with self.subTest(old=old, new=new):
                asm = ASM.replace(old, new)
                self.assertEqual(word_btst(asm, IR), (asm, []))


if __name__ == "__main__":
    unittest.main()
