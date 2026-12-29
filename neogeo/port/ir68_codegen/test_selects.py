"""Vérification indépendante des select i16 suivis d'un décalage sur 68000."""
import unittest
from bool68 import scaled_selects,VERSION
IR="""define internal fastcc void @select_word() {
start:
  %a = load i16, ptr inttoptr (i32 1049360 to ptr), align 16, !noundef !2
  %3 = icmp eq i16 %a, 0
  %k = select i1 %3, i16 4, i16 0
  ret void
}"""
ASM="""select_word:
 move.l #1049360, %a1
 cmpi.w #0, (%a1)
 seq %d4
 and.l #255, %d4
 lsl.w #2, %d4
 rts
.Lfunc_end1:
.ident """+VERSION
class SelectWord(unittest.TestCase):
    def test_sound_port(self):
        from compiler import sound_port
        s="  store volatile i8 %cmd, ptr inttoptr (i32 3276800 to ptr), align 131072"
        self.assertTrue(sound_port(s))
        self.assertTrue(sound_port(s.replace("%cmd","65")))
        for old,new in (("i8","i16"),("3276800","3276802"),("store","load"),("volatile ",""),("store","; store")):
            self.assertFalse(sound_port(s.replace(old,new)))
    def test_mask(self):
        for cc in ['eq','ne']:
            for shift in range(1,9):
                asm=ASM.replace('seq ', 's'+cc+' ').replace('#2,','#%d,'%shift)
                ir=IR.replace('eq i16',cc+' i16').replace('i16 4,','i16 %d,'%(1<<shift))
                fixed,sites=scaled_selects(asm,ir)
                self.assertEqual(fixed,asm.replace('#255,','#1,'))
                self.assertEqual(len(sites),1)
                self.assertEqual(scaled_selects(fixed,ir),(fixed,[]))
                for raw in [0,1,32767,32768,65535]:
                    yes=(raw==0)==(cc=='eq')
                    self.assertEqual(((255 if yes else 0)&1)<<shift, (1<<shift) if yes else 0)
    def test_divergence(self):
        for old,new in [('1049360','1049362'),('eq i16','ne i16'),('i16 4','i16 8'),('i16 4, i16 0','i16 0, i16 4'),('i16 4','i16 -4'),('ret void','call void @other(i1 %3)'),('ret void','call void @other(i16 %a)'),('ret void','call void asm "",""()'),('i16 %a, 0','i16 %a, 1'),('load i16','load volatile i16'),('inttoptr','inttoptr (i32 1049360 to ptr) inttoptr')]:
            self.assertEqual(scaled_selects(ASM,IR.replace(old,new)),(ASM,[]))
    def test_registers(self):
        for old,new in [('(%a1)','(%a0)'),('seq %d4','seq %d2'),('seq','sne'),('lsl.w','lsr.w'),('#255','#127'),('#2,','#3,'),('rts','move.l #1049360, %a2'),(VERSION,'unsupported'),('select_word','another'),('and.l','move.w %d1,%d4\n and.l')]:
            asm=ASM.replace(old,new)
            self.assertEqual(scaled_selects(asm,IR),(asm,[]))
if __name__=='__main__':unittest.main()