"""Régression des tables constantes locales m68k. Aucun fichier de jeu requis."""
import unittest
from stack_words import check_stack_words

IR="""define internal void @inspect() {
start:
  %tab = alloca [8 x i8], align 2
  %one = getelementptr inbounds i8, ptr %tab, i32 2
  %two = getelementptr inbounds i8, ptr %tab, i32 4
  %three = getelementptr inbounds i8, ptr %tab, i32 6
  store i16 4, ptr %one, align 2
  store i16 5, ptr %two, align 2
  store i16 3, ptr %three, align 2
  %p = getelementptr inbounds i16, ptr %tab, i32 %i
  %u = load i16, ptr %p, align 2
  ret void
}"""
ASM="""
inspect:
 move.w #3, (38,%sp)
 move.l #262149, (34,%sp)
.LBB9_1:
 move.w (32,%sp), %d7
 add.l #2, %d1
 bcs .LBB9_1
.Lfunc_end9:
"""

class StackWords(unittest.TestCase):
    def test_bad(self):
        with self.assertRaisesRegex(ValueError,'inspect.*%tab'):check_stack_words(IR,ASM)
    def test_iterator(self):
        ir=IR.replace('i32 6','i32 16').replace('i32 4','i32 14').replace('i32 2','i32 12').replace('[8 x','[18 x').replace('ptr %tab, i32 %i','ptr %one, i32 %i')
        with self.assertRaises(ValueError):check_stack_words(ir,ASM.replace('(32,','(22,'))
    def test_indexed(self):
        check_stack_words(IR,ASM.replace('(32,%sp)','(32,%sp,%d1)'))
    def test_other_function(self):
        check_stack_words(IR,ASM.replace('inspect','other'))
    def test_constant(self):
        check_stack_words(IR.replace('i32 %i','i32 2'),ASM)
    def test_store_to_base(self):
        check_stack_words(IR,ASM.replace('inspect:','inspect:\n move.w #8, (32,%sp)'))
    def test_other_literals(self):
        check_stack_words(IR,ASM.replace('#3,','#9,'))
    def test_no_loop(self):
        check_stack_words(IR,ASM.replace('bcs .LBB9_1','bcs .LBB9_2'))

if __name__=='__main__':unittest.main()
