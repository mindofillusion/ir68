"""Le masque de sélection doit être prouvé des deux côtés, IR et assembleur."""
import runpy
import unittest
from pathlib import Path

from bool68 import VERSION
from mask_select68 import mask_selects

IR = """define dso_local noundef i32 @read(i32 noundef %x) {
start:
  %bits = and i32 %x, 140
  %ok = icmp eq i32 %bits, 0
  %data = lshr i32 %x, 16
  %ans = select i1 %ok, i32 %data, i32 -1
  ret i32 %ans
}
"""

ASM = """read:
    move.l (4,%sp), %d1
    move.l %d1, %d2
    moveq #16, %d0
    lsr.l %d0, %d2
    and.l #140, %d1
    cmpi.l #1, %d1
    subx.l %d0, %d0
    not.l %d0
    or.l %d2, %d0
    rts
.Lfunc_end0:
    .ident "VERSION"
""".replace("VERSION", VERSION)


class Selection(unittest.TestCase):
    def test_guard(self):
        guard = runpy.run_path(str(Path(__file__).resolve().parents[1] /
                                   "ir68_3d/tools/ccr.py"))["check_assembly"]
        with self.assertRaises(ValueError):
            guard(ASM)
        fixed, sites = mask_selects(ASM, IR)
        self.assertEqual(sites, [dict(function="read", mask=140, register="%d1")])
        self.assertIn("tst.l %d1\n    sne %d0\n    ext.w %d0\n    ext.l %d0", fixed)
        self.assertNotIn("subx.l", fixed)
        guard(fixed)
        self.assertEqual(mask_selects(fixed, IR), (fixed, []))

    def test_reject_ir(self):
        for old, new in [("@read", "@other"), ("140", "141"), ("icmp eq", "icmp ne"),
                         ("i32 -1", "i32 0"), ("%bits, 0", "%x, 0"),
                         ("ret i32 %ans", "ret i32 %data"), ("  %data =", "  call void asm sideeffect\n  %data ="),
                         ("  %data =", "  br label %more\nmore:\n  %data =")]:
            with self.subTest(old=old):
                self.assertEqual(mask_selects(ASM, IR.replace(old, new)), (ASM, []))

    def test_reject_asm(self):
        for old, new in [(VERSION, "version inconnue"), ("#140", "#141"), ("#1,", "#2,"),
                         ("cmpi.l", "cmpi.w"), ("subx.l %d0, %d0", "subx.l %d2, %d0"),
                         ("not.l", "neg.l"), ("or.l %d2", "or.l %d0"),
                         ("    rts", "    move.l %d1, %d0\n    rts"),
                         ("    cmpi", ".Lalternate:\n    cmpi")]:
            with self.subTest(old=old):
                asm = ASM.replace(old, new)
                self.assertEqual(mask_selects(asm, IR), (asm, []))
