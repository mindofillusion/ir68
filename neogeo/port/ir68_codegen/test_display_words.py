import tempfile
import unittest
from pathlib import Path
from width68 import word_shift
from logical68 import logical
from present68 import GENERATED, emit, transfer


class Guard(unittest.TestCase):
    def test_two_volatile_reads(self):
        asm = """double:
 move.l #1049120, %a0
 move.w (%a0), %d1
 and.l #65535, %d1
 moveq #16, %d2
 move.l $100220, %d0
 lsl.l %d2, %d0
 or.l %d1, %d0
.Lfunc_end0:
"""
        ir = """define i32 @double() {
  %0 = load volatile i16, ptr inttoptr (i32 1049120 to ptr), align 32
  %1 = load volatile i16, ptr inttoptr (i32 1049120 to ptr), align 32
  %b = zext i16 %1 to i32
  %c = shl nuw i32 %b, 16
  %d = zext i16 %0 to i32
  %e = or i32 %c, %d
  ret i32 %e
}
"""
        fixed, hits = word_shift(asm, ir)
        self.assertEqual(hits, [['double','0x100220']])
        self.assertEqual(fixed, asm.replace('move.l $','move.w $'))
        self.assertEqual(word_shift(fixed, ir), (fixed, []))
        for other in ('i32', 'float', 'i8'):
            mixed = ir.replace('volatile i16', 'volatile ' + other, 1)
            diagnostics = []
            self.assertEqual(word_shift(asm, mixed, diagnostics), (asm, []))
            self.assertEqual(diagnostics[0][:2], ['double', '0x100220'])
        for bad in (ir.replace('volatile ', '', 1), ir.replace('shl nuw', 'lshr'),
                    ir.replace('  ret', '  %x = load i32, ptr %p\n  ret')):
            self.assertEqual(word_shift(asm, bad), (asm, []))

    def test_word(self):
        asm = "probe:\n moveq #16, %d1\n move.l $100000, %d0\n lsl.l %d1, %d0\n.Lfunc_end0:\n"
        ir = """define i32 @probe() {
  %a = load volatile i16, ptr inttoptr (i32 1048576 to ptr)
  %b = zext i16 %a to i32
  %c = shl i32 %b, 16
  ret i32 %c
}
"""
        out,hits = word_shift(asm,ir)
        self.assertEqual(out,asm.replace('move.l','move.w'))
        self.assertEqual(len(hits),1)
        self.assertFalse(word_shift(out,ir)[1])
        self.assertFalse(word_shift(asm.replace('%d1','%d0'),ir)[1])
        repeated = ir.replace("  ret", "  %d = load i32, ptr inttoptr (i32 1048576 to ptr)\n  ret")
        for bad in (repeated, ir.replace('volatile ',''), ir.replace('i16','i8'),
                    ir.replace('1048576','1048578'),ir.replace('zext','sext')):
            self.assertEqual(word_shift(asm,bad),(asm,[]))

    def test_logic(self):
        asm = "paint:\n seq %d1\n and.l #255, %d1\n move.w %d1, $100000\n.Lfunc_end0:\n"
        ir = """define void @paint(i1 %v) {
  %w = zext i1 %v to i16
  store volatile i16 %w, ptr inttoptr (i32 1048576 to ptr)
  ret void
}
"""
        self.assertEqual(logical(asm,ir)[0],asm.replace('#255','#1'))
        self.assertFalse(logical(asm,ir.replace('zext','sext'))[1])
        self.assertFalse(logical(asm.replace('$100000','$100002'),ir)[1])

        duplicate=ir.replace("  ret void", "  store volatile i16 7, ptr inttoptr (i32 1048576 to ptr)\n  ret void")
        self.assertFalse(logical(asm,duplicate)[1])

    def test_shift(self):
        asm = "probe:\n seq %d1\n and.l #255, %d1\n lsl.l #1, %d1\n.Lfunc_end0:\n"
        ir = "define i32 @probe(i1 %v) {\n  %r = select i1 %v, i32 2, i32 0\n  ret i32 %r\n}\n"
        self.assertEqual(logical(asm,ir)[0],asm.replace("#255","#1"))
        self.assertFalse(logical(asm,ir.replace("i32 2,", "i32 4,"))[1])

        double = asm.replace(".Lfunc_end", " lsl.l #1, %d4\n.Lfunc_end")
        self.assertEqual(logical(double,ir),(double,[]))

    def test_display(self):
        sym = "ir68_scb3_100400_96_100800_32"
        with tempfile.TemporaryDirectory() as d:
            obj = Path(d)/"frame.o"
            self.assertEqual(emit("declare void @"+sym+"()\n",obj),[sym])
            self.assertEqual(obj.with_suffix('.scb3.s').read_text(),GENERATED+transfer(sym))
            self.assertEqual(emit("",obj),[])
            self.assertFalse(obj.with_suffix('.scb3.s').exists())
            manual = obj.with_suffix('.scb3.s')
            manual.write_text('rts\n')
            self.assertEqual(emit("",obj),[])
            with self.assertRaises(FileExistsError):
                emit("declare void @"+sym+"()\n",obj)
            self.assertEqual(manual.read_text(),'rts\n')
        for s in ["100401_1_100800_1","100400_96_100402_1","100400_127_100800_64",
                  "100400_0_100800_1","10f2fe_1_100800_1","100400_1_200000_1"]:
            with self.assertRaises(ValueError):
                transfer("ir68_scb3_"+s)

    def test_address_extension(self):
        from flags68 import extend_address_words
        for n in range(7):
            reg = f"%a{n}"
            for after in ("beq .Lskip", "moveq #12, %d7", "move.l %d0, %a1"):
                asm = f"  ext.l\t{reg} | signé\n  {after}\n"
                out = f"  movea.w {reg},{reg}\n  cmpa.l #0,{reg} | signé\n  {after}\n"
                self.assertEqual(extend_address_words(asm), out)
                self.assertEqual(extend_address_words(out), out)
        untouched = " ext.l %d1\n ext.l %a7\n | ext.l %a2\n ext.l %a22\n"
        self.assertEqual(extend_address_words(untouched), untouched)
