import unittest
from address68 import address_words

class AddressWords(unittest.TestCase):
    def test_mask(self):
        for r in range(7):
            reg=f"%a{r}"
            for literal in ("65535", "$FFFF", "0xffff"):
                a,sites=address_words(f"\tand.l #{literal}, {reg}\n")
                self.assertEqual(sites,[("zext16",reg)])
                self.assertEqual(a.splitlines(),["\tmove.l "+reg+",-(%sp)","\tclr.w (%sp)","\ttst.l (%sp)","\tmovea.l (%sp)+,"+reg])
                self.assertEqual(address_words(a),(a,[]))

    def test_signed(self):
        a,sites=address_words("ext.l %a5\n cmpi.w #5,%d2")
        self.assertEqual(a,"movea.w %a5,%a5\n cmpi.w #5,%d2")
        self.assertEqual(sites,[("sext16","%a5")])

    def test_not_eligible(self):
        for line in ("and.l #65535,%a7","and.l #65535,%sp","and.l #65535,%d0",
                     "and.l #255,%a1","ext.l %a0\n bne .L1","ext.l %d0\n cmp.w %d0,%d1",
                     "| and.l #65535,%a0","and.l #65535,(%a0)"):
            self.assertEqual(address_words(line),(line,[]))

if __name__=="__main__":
    unittest.main()

