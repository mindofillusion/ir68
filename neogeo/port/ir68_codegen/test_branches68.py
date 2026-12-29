"""À exécuter dans une copie SER5 avec IR68_VASM et TMPDIR définis."""
import tempfile
import unittest
from branches68 import assemble, CC
from lower import emit_view


class Branches(unittest.TestCase):
    def build(self, code, mode="relax", origin=None):
        with tempfile.TemporaryDirectory() as work:
            return assemble(code, work, mode, origin)

    def test_short(self):
        for count, prefix in [(0,"60000002"), (2,"6002"), (126,"607e"), (128,"60000082")]:
            pad = [f"dcb.b {count},0"] if count else []
            data, _, _ = self.build(["bra.w outx", *pad, "outx:", "rts"])
            self.assertTrue(data.startswith(bytes.fromhex(prefix)))
        for count, suffix in [(126,"6080"), (128,"6000ff7e")]:
            data, _, _ = self.build(["again:", f"dcb.b {count},0", "bra.s again"])
            self.assertTrue(data.endswith(bytes.fromhex(suffix)))

    def test_cascade(self):
        code = ["bne.s nearx", "bsr.s farx", "dcb.b 124,0", "nearx:", "nop", "nop", "farx:", "rts"]
        data, _, report = self.build(code)
        self.assertEqual(report["passes"], 3)
        self.assertEqual(data[:8].hex(), "6600008261000082")

    def test_word(self):
        for count, prefix in [(32764,"61007ffe"), (32766,"4eb900009004")]:
            data, _, _ = self.build(["bsr.s endx", f"dcb.b {count},0", "endx:", "rts"], origin=4096)
            self.assertTrue(data.startswith(bytes.fromhex(prefix)))
        data, _, _ = self.build(["again:", "dcb.b 32766,0", "dbra d7,again"])
        self.assertEqual(data[-4:].hex(), "51cf8000")
        for op in ["dbra d7,", "bra.w ", "bsr.s ", "bge.s "]:
            with self.assertRaises(ValueError):
                self.build(["again:", "dcb.b 32768,0", op+"again"])

    def test_absolute(self):
        for cc, name in enumerate(CC):
            code = ["again:", "dcb.b 32768,0", f"b{name}.w again"]
            data, _, _ = self.build(code, origin=0x2000)
            prefix = bytes([0x60 + (cc ^ 1), 6]) if cc >= 2 else b""
            jump = "4eb9" if cc == 1 else "4ef9"
            self.assertEqual(data[32768:], prefix + bytes.fromhex(jump+"00002000"))

    def test_strict(self):
        data, _, _ = self.build(["bra.w outx","nop","outx:","rts"], "strict")
        self.assertEqual(data.hex(), "600000044e714e75")
        for code in [["bra.s x","x:","rts"], ["bra.s x","dcb.b 128,0","x:","rts"],
                     ["x:","x:","rts"], ["beq.w missing"], ["bra.l x","x:","nop"]]:
            with self.assertRaises(ValueError):
                self.build(code, "strict")

    def test_widths(self):
        for op in ["move.b #256,d0", "move.b #-129,d0", "cmpi.w #65536,d1",
                   "move.l #$100000000,d3", "move.b a0,d0", "muls.l d0,d1",
                   "lsl.w #9,d1", "addq.l #9,a0", "btst #8,(a0)", "move #1,d0"]:
            with self.assertRaises(ValueError, msg=op):
                self.build([op])
        for op in ["moveq #128,d0", "moveq #-129,d0", "subq.w #9,d1"]:
            with self.assertRaises(ValueError):
                self.build([op], "strict")
        data, _, report = self.build(["moveq #-128,d0","moveq #127,d1","moveq #128,d0",
                                      "subq.w #9,d1","addq.b #255,d0","move.l #$ffffffff,d3"])
        self.assertEqual(len(report["operands"]), 3)
        self.assertEqual(data.hex(),"7080727f203c0000008004410009060000ff263cffffffff")

    def test_displacements(self):
        for op in ["move.w 128(a0,d0.w),d1", "move.l -129(a1,d3.l),d0",
                   "move.w 32768(sp),d0", "lea -32769(a1),a0"]:
            with self.assertRaises(ValueError, msg=op):
                self.build([op])
        data, _, _ = self.build(["move.w -128(a0,d0.w),d1", "move.w 32767(sp),d0"])
        self.assertEqual(data.hex(), "32300080302f7fff")
        with self.assertRaises(ValueError):
            self.build(["bra.s Exit", "exit:", "rts"])

    def test_branch_byte_alias(self):
        for cc, name in enumerate(CC):
            code = [f"b{name}.b nextx", "nop", "nextx:", "rts"]
            data, asm, report = self.build(code, "strict")
            self.assertEqual(data[:2], bytes([0x60 + cc, 2]))
            self.assertIn(f"b{name}.s nextx", asm)
            self.assertEqual(report["sites"][0]["source"], code[0])
        code = ["bsr.b target", "dcb.b 128,0", "target:", "rts"]
        with self.assertRaises(ValueError):
            self.build(code, "strict")
        data, _, _ = self.build(code)
        self.assertEqual(data[:4].hex(), "61000082")
        with self.assertRaises(ValueError):
            self.build(["bra.b target", "target:", "rts"], "strict")

    def test_moveq_width(self):
        for mode in ("strict", "relax"):
            for op in ("moveq.b #1,d0", "moveq.w #-1,d1", "moveq.b #128,d2"):
                with self.assertRaisesRegex(ValueError, "ligne 2.*MOVEQ"):
                    self.build(["nop", op], mode)
            data, _, layout = self.build(["moveq.l #-1,d1", "moveq #0,d2"], mode)
            self.assertEqual(data.hex(), "72ff7400")
            self.assertFalse(layout["operands"])
        with self.assertRaises(ValueError):
            self.build(["moveq.l #128,d0"], "strict")
        data, _, layout = self.build(["moveq.l #128,d0"])
        self.assertEqual(data.hex(), "203c00000080")
        self.assertEqual(layout["operands"][0]["replacement"], "move.l #128,d0")

    def test_driver(self):
        import os
        import struct
        import subprocess
        from pathlib import Path
        from compiler import optimize
        from object51 import Object
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            ll = folder / "sample.ll"
            ll.write_text("""target triple = "m68k-unknown-linux-gnu"
define dso_local i32 @product(i16 noundef signext %x, i16 noundef signext %y) {
  %a = sext i16 %x to i32
  %b = sext i16 %y to i32
  %p = mul i32 %a, %b
  ret i32 %p
}
""")
            src = folder / "fixture.s"
            src.write_text("    section .text.product,code\n    xdef product\nproduct:\n    dcb.b 128,0\n")
            raw = folder / "fixture.o"
            subprocess.run([os.environ["IR68_VASM"], "-quiet", "-m68000", "-Felf",
                            "-o", raw, src], check=True)
            # vasm produit un symbole non typé. Simuler les attributs ELF de rustc.
            obj = Object(raw.read_bytes())
            pos, = [s[-1] for s in next(iter(obj.syms.values())) if s[0] == "product"]
            struct.pack_into(">IB", obj.raw, pos+8, 128, 0x12)
            raw.write_bytes(obj.raw)
            for mode in ("legacy", "strict", "relax"):
                out = folder / (mode+".o")
                info = optimize(ll, raw, out, branch_mode=mode)["product"]
                if mode != "legacy":
                    self.assertEqual(info["layout"]["mode"], mode)
                result = Object(out.read_bytes())
                section = result.names.index(".text.product")
                self.assertEqual(result.contents(section).hex(), "302f0006c1ef000a4e75")

    def test_projection(self):
        code = emit_view(0x100000)
        strict, _, _ = self.build(code, "strict")
        relaxed, _, layout = self.build(code)
        self.assertEqual(len(layout["sites"]), 8)
        self.assertEqual(len(strict)-len(relaxed), 8)
        self.assertEqual(relaxed.count(bytes.fromhex("51abcdef")), 1)


if __name__ == "__main__":
    unittest.main()
