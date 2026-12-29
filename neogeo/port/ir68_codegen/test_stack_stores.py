"""Régressions m68k à exécuter uniquement sur le SSD du banc SER5."""
import unittest
from stack_words import check_stack_words

INDEX = """define void @plan() {
start:
  %xs = alloca [42 x i8], align 2
  br label %body

body:
  %x = phi i16 [ %nextx, %body ], [ 0, %start ]
  %i = phi i32 [ %next, %body ], [ 0, %start ]
  %p = getelementptr inbounds i8, ptr %xs, i32 %i
  %next = add nuw nsw i32 %i, 2
  store i16 %x, ptr %p, align 2
  %nextx = add i16 %x, 2048
  %done = icmp eq i32 %next, 42
  br i1 %done, label %exit, label %body

exit:
  ret void
}"""
ITER = """define void @plan(ptr %end) {
start:
  %xs = alloca [42 x i8], align 2
  br label %body

body:
  %x = phi i16 [ %nextx, %body ], [ 0, %start ]
  %it = phi ptr [ %next, %body ], [ %xs, %start ]
  %next = getelementptr inbounds i8, ptr %it, i32 2
  store i16 %x, ptr %it, align 2
  %nextx = add i16 %x, 2048
  %done = icmp eq ptr %next, %end
  br i1 %done, label %exit, label %body

exit:
  ret void
}"""
FILL = """define void @plan(i16 %zoom) {
start:
  %xs = alloca [42 x i8], align 2
  br label %repeat

repeat:
  %i = phi i32 [ 0, %start ], [ %next, %repeat ]
  %p = getelementptr inbounds i16, ptr %xs, i32 %i
  store i16 %zoom, ptr %p, align 2
  %next = add nuw nsw i32 %i, 1
  %done = icmp eq i32 %next, 21
  br i1 %done, label %exit, label %repeat

exit:
  ret void
}"""
ASM = """plan:
.LBB29_94:
 move.w %d0, (196,%sp)
 add.w #2048, %d0
 add.l #2, %d1
 move.l %d1, %d4
 sub.l #42, %d4
 bne .LBB29_94
.Lfunc_end29:
"""
DYNAMIC = ASM.replace('move.l %d1','move.l %d2').replace('sub.l #42','sub.l %d1')
FLAT = ASM.replace(' add.w #2048, %d0\n','')

class Writes(unittest.TestCase):
    def test_index(self):
        with self.assertRaisesRegex(ValueError,r'plan.*%xs.*196.*LBB29_94'):
            check_stack_words(INDEX,ASM)

    def test_iterator(self):
        with self.assertRaisesRegex(ValueError,r'%it.*%xs'):
            check_stack_words(ITER,DYNAMIC)

    def test_fill(self):
        with self.assertRaisesRegex(ValueError,'écriture fixe'):
            check_stack_words(FILL,FLAT)

    def test_other_function(self):
        check_stack_words(INDEX,'plan:\n rts\n.Lfunc_end0:\n'+ASM.replace('plan:','other:'))

    def test_register_index(self):
        check_stack_words(INDEX,ASM.replace('(196,%sp)','(0,%a0,%d1)'))

    def test_indirect(self):
        check_stack_words(ITER,DYNAMIC.replace('(196,%sp)','(%a1)'))

    def test_different_bound(self):
        check_stack_words(FILL,FLAT.replace('#42','#40'))

    def test_different_step(self):
        check_stack_words(INDEX,ASM.replace('#2048','#1024'))

    def test_different_index(self):
        check_stack_words(ITER,DYNAMIC.replace('sub.l %d1','sub.l %d6'))

    def test_fixed_store_in_ir(self):
        check_stack_words(INDEX.replace('ptr %p, align','ptr %xs, align'),ASM)

    def test_unrelated_comparison(self):
        check_stack_words(FILL.replace('icmp eq i32 %next','icmp eq i32 %i'),FLAT)

    def test_wrong_back_edge(self):
        check_stack_words(INDEX,ASM.replace('bne .LBB29_94','bne .LBB29_93'))

    def test_nonlocal(self):
        check_stack_words(ITER.replace('%xs = alloca [42 x i8], align 2','; external')
                              .replace('@plan(ptr %end)','@plan(ptr %end, ptr %xs)'),DYNAMIC)

    def test_mixed_shapes(self):
        check_stack_words(FILL,ASM)
        check_stack_words(INDEX,FLAT)
        check_stack_words(ITER,ASM)

