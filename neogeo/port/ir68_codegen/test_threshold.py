import unittest
from bool68 import scaled_selects,VERSION

IR="""define internal fastcc void @phase() {
entry:
  %v = load volatile i16, ptr inttoptr (i32 1049122 to ptr), align 2
  %c = icmp ugt i16 %v, 3
  br i1 %c, label %done, label %again

again:
  %w = load volatile i16, ptr inttoptr (i32 1049122 to ptr), align 2
  %d = icmp ugt i16 %w, 1
  %k = select i1 %d, i32 2, i32 0
  br label %done

done:
  %p = phi i32 [ %k, %again ], [ 1, %entry ]
  ret void
}"""
ASM="""phase:
 move.l #1049122, %a0
 move.w (%a0), %d0
 and.l #65535, %d0
 sub.l #3, %d0
 bls .LBB0_1
 moveq #1, %d0
 bra .LBB0_2
.LBB0_1:
 move.w (%a0), %d0
 and.l #65535, %d0
 sub.l #1, %d0
 shi %d0
 and.l #255, %d0
 lsl.l #1, %d0
.LBB0_2:
 rts
.Lfunc_end0:
.ident """+VERSION

class Threshold(unittest.TestCase):
    def test_domain(self):
        fixed,sites=scaled_selects(ASM,IR)
        self.assertEqual(fixed,ASM.replace("#255,","#1,"))
        self.assertEqual(len(sites),1)
        self.assertEqual(scaled_selects(fixed,IR),(fixed,[]))
        for second in range(65536):
            cc=255 if second>1 else 0
            self.assertEqual((cc&1)<<1,2 if second>1 else 0)

    def test_refuse(self):
        for a,b in [("ugt","sgt"),("i32 2,","i32 4,"),("i32 0","i32 1"),("volatile ",""),("1049122","1049120"),("ret void","call void @use(i16 %w)")]:
            self.assertEqual(scaled_selects(ASM,IR.replace(a,b)),(ASM,[]))
        for a,b in [("shi","sls"),("bls","bhi"),("lsl.l","lsl.w"),("and.l #255, %d0","and.l #255, %d1"),(VERSION,"other"),("rts","bra .LBB0_1")]:
            code=ASM.replace(a,b)
            self.assertEqual(scaled_selects(code,IR),(code,[]))
