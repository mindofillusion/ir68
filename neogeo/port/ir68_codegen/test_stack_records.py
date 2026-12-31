"""Régressions des groupes de quatre mots. Banc SER5 uniquement."""
import unittest
from stack_words import check_stack_words

IR = """%"scene::Block<true>" = type { i16, i16, i16, i16 }
declare void @put(ptr)
define void @"group$four"() {
entry:
  %list = alloca [32 x i8], align 2
  %one = alloca [8 x i8], align 2
  br label %fill

fill:
  %i = phi i32 [ 0, %entry ], [ %inext, %fill ]
  %to = getelementptr inbounds %"scene::Block<true>", ptr %list, i32 %i
  store i64 -281474976710656, ptr %to, align 2
  %inext = add nuw nsw i32 %i, 1
  %ready = icmp eq i32 %inext, 4
  br i1 %ready, label %send, label %fill

send:
  %j = phi i32 [ 0, %fill ], [ %jnext, %send ]
  %jnext = add nuw nsw i32 %j, 1
  %from = getelementptr inbounds %"scene::Block<true>", ptr %list, i32 %j
  %pair = load i64, ptr %from, align 2
  store i64 %pair, ptr %one, align 2
  call void @put(ptr %one)
  %done = icmp eq i32 %jnext, 4
  br i1 %done, label %exit, label %send

exit:
  ret void
}"""
ASM = """group$four:
 moveq #0, %d0
.LBB1_1:
 move.l #-65536, (112,%sp)
 move.l #0, (116,%sp)
 add.l #8, %d0
 move.l %d0, %d1
 sub.l #32, %d1
 bne .LBB1_1
 moveq #0, %d2
 lea (144,%sp), %a3
.LBB1_2:
 move.l (116,%sp), (148,%sp)
 move.l (112,%sp), (144,%sp)
 move.l %a3, (%sp)
 jsr put
 add.w #1, %d4
 add.l #48, %d6
 add.l #8, %d2
 move.l %d2, %d0
 sub.l #32, %d0
 bne .LBB1_2
.Lfunc_end1:
"""

class Records(unittest.TestCase):
    def test_repeated_words(self):
        from bool68 import VERSION
        from stack_words import repeated_words
        ir = """target triple = "m68k-unknown-linux-gnu"
%Ray = type { i16, i16, i16, i16 }
define void @example() {
entry:
  %r = alloca [32 x i8], align 2
  br label %repeat_loop_body2

repeat_loop_body2:
  %i = phi i32 [ 0, %entry ], [ %next, %repeat_loop_body2 ]
  %p = getelementptr inbounds %Ray, ptr %r, i32 %i
  store i16 -1, ptr %p, align 2
  %q = getelementptr inbounds i8, ptr %p, i32 2
  store i16 0, ptr %q, align 2
  %s = getelementptr inbounds i8, ptr %p, i32 4
  store i16 0, ptr %s, align 2
  %t = getelementptr inbounds i8, ptr %p, i32 6
  store i16 0, ptr %t, align 2
  %next = add nuw nsw i32 %i, 1
  %stop = icmp eq i32 %next, 4
  br i1 %stop, label %end, label %repeat_loop_body2

end:
  ret void
}"""
        asm = '.text\nexample:\n suba.l #160, %sp\n' + ASM.split('four:\n')[1].split(' moveq #0, %d2')[0]
        asm += ' lea (112,%sp), %a0\n.Lfunc_end1:\n.ident "' + VERSION + '"\n'
        fixed, sites = repeated_words(asm, ir)
        self.assertEqual(len(sites), 1)
        self.assertIn('(112,%sp,%d0)', fixed)
        self.assertIn('(116,%sp,%d0)', fixed)
        self.assertEqual(repeated_words(fixed, ir), (fixed, []))
        for bad in (asm.replace('#0, %d0','#1, %d0'), asm.replace('#32,','#24,'),
                    asm.replace('116,%sp','114,%sp'), asm.replace(VERSION,'other')):
            self.assertEqual(repeated_words(bad, ir), (bad, []))
        for bad in (ir.replace('i16 -1','i16 1'), ir.replace('%next, 4','%next, 3')):
            self.assertEqual(repeated_words(asm, bad), (asm, []))
        with self.assertRaises(ValueError):
            repeated_words(asm.replace('112,%sp','128,%sp').replace('116,%sp','132,%sp'), ir)

    def test_bad_quoted(self):
        with self.assertRaisesRegex(ValueError,r'group\$four.*%j.*%list.*112.*LBB1_1.*LBB1_2'):
            check_stack_words(IR,ASM)

    def test_plain_symbol(self):
        ir=IR.replace('@"group$four"','@plain').replace('%"scene::Block<true>"','%Block')
        with self.assertRaisesRegex(ValueError,'structure de 8 octets'):
            check_stack_words(ir,ASM.replace('group$four','plain'))

    def test_positive_words(self):
        # 0x0000000200000003
        ir=IR.replace('-281474976710656','8589934595')
        asm=ASM.replace('#-65536,','#2,').replace('#0, (116','#3, (116')
        with self.assertRaisesRegex(ValueError,'structure de 8 octets'):
            check_stack_words(ir,asm)

    def test_writes_indexed(self):
        check_stack_words(IR,ASM.replace('#-65536, (112,%sp)','#-65536, (112,%sp,%d0)'))

    def test_read_indexed(self):
        check_stack_words(IR,ASM.replace('move.l (116,%sp),','move.l (116,%sp,%d2),'))

    def test_layout(self):
        check_stack_words(IR.replace('i16, i16, i16, i16','i32, i32'),ASM)

    def test_sibling_symbol(self):
        check_stack_words(IR,ASM.replace('group$four:','group$other:'))

    def test_different_functions(self):
        check_stack_words(IR,ASM.replace(' moveq #0, %d2','.Lfunc_end0:\nsibling:\n moveq #0, %d2'))

    def test_different_source_slot(self):
        check_stack_words(IR,ASM.replace('move.l (112,%sp),','move.l (108,%sp),'))

    def test_value_or_order(self):
        check_stack_words(IR,ASM.replace('#-65536,','#-65535,'))
        check_stack_words(IR,ASM.replace('#-65536,','#0,').replace('#0, (116','#-65536, (116'))

    def test_step_and_exit(self):
        check_stack_words(IR.replace('i32 %i, 1','i32 %i, 2'),ASM)
        check_stack_words(IR.replace('i32 %jnext, 4','i32 %jnext, 3'),ASM)
        check_stack_words(IR,ASM.replace('sub.l #32, %d0','sub.l #24, %d0'))

    def test_no_backedge(self):
        check_stack_words(IR,ASM.replace('bne .LBB1_2','bne .LBB1_1'))

    def test_distinct_origins(self):
        ir=IR.replace('  %one =','  %other = alloca [32 x i8], align 2\n  %one =')
        check_stack_words(ir.replace('ptr %list, i32 %j','ptr %other, i32 %j'),ASM)

    def test_overlap_within_array(self):
        check_stack_words(IR,ASM.replace('148,%sp','128,%sp').replace('144,%sp','124,%sp'))

    def test_constant_index(self):
        check_stack_words(IR.replace('ptr %list, i32 %j','ptr %list, i32 1'),ASM)

    def test_not_a_copy(self):
        check_stack_words(IR.replace('store i64 %pair,','store i64 0,'),ASM)

