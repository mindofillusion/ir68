"""Tests de sélection et de refus de la passe IR68_COMPACT, sur SER5."""
import unittest
from unittest.mock import patch

from compact68 import compact, rewrite, stack, audit
from lower import Keep

HEADER = '.section .text.example,"ax",@progbits\n'


def convert(lines):
    result, changes = rewrite(HEADER + lines)
    return result[len(HEADER):], changes


class Compact(unittest.TestCase):
    def test_stack(self):
        for direction, sign in (("adda", 1), ("suba", -1)):
            for i in range(1, 9):
                self.assertEqual(stack(direction, sign*i), f"addq.l #{i},%sp")
                self.assertEqual(stack(direction, -sign*i), f"subq.l #{i},%sp")
            for n in (-32768, -9, 9, 32767):
                self.assertEqual(stack(direction, sign*n), f"lea ({n},%sp),%sp")
            for n in (-32769, 0, 32768):
                self.assertIsNone(stack(direction, sign*n))

    def test_compare_to_zero(self):
        for width in "bwl":
            test = f"cmpi.{width} #0,%d1\n"
            self.assertEqual(convert(test), (f"tst.{width} %d1\n", {"test_zero": 1}))
            producer = f"and.{width} #1,%d1\n"
            self.assertEqual(convert(producer + test), (producer + "\n", {"reuse_flags": 1}))
            for label in (".Lbb:\n", "\n", "   | commentaire\n"):
                self.assertEqual(convert(producer + label + test)[1], {"test_zero": 1})

    def test_preserve_flags(self):
        for producer in ("add.l %d0,%d1", "sub.l %d0,%d1", "move.w %d0,%d1",
                         "move.l %d0,%d2", "move.l %d1,%a0", "movem.l (%sp),%d1"):
            self.assertEqual(convert(producer + "\ncmpi.l #0,%d1\n")[1], {"test_zero": 1})

    def test_status_register_copy(self):
        for src in ("%sr", "%ccr"):
            text = f"move.w {src},%d0\ncmpi.w #0,%d0\n"
            self.assertEqual(convert(text)[1], {"test_zero": 1})

    def test_zero_extend(self):
        for source in ("%d3", "(%sp)", "(2,%sp)"):
            code = f"move.w {source},%d1\nand.l #65535,%d1\n"
            self.assertEqual(convert(code), (f"moveq #0,%d1\nmove.w {source},%d1\ntst.l %d1\n",
                                             {"zero_extend": 1}))
        self.assertIn("move.b %d3,%d1", convert("move.l %d3,%d1\nand.l #255,%d1\n")[0])

    def test_refusals(self):
        for line in ("move.l %d1,%d1\nand.l #255,%d1", "move.l %a0,%d1\nand.l #255,%d1",
                     "move.l (%sp),%d1\nand.l #65535,%d1", "move.b (%a2),%d1\nand.l #255,%d1",
                     "move.w (0,%a2,%d1),%d1\nand.l #65535,%d1", "cmpi.w #0,(%a1)",
                     "cmpi.w #0,%a1", "cmpi.b #2,%d3", "suba.w #4,%sp", "adda.l #4,%a1"):
            self.assertEqual(convert(line + "\n"), (line + "\n", {}))
        for header in ('', '.section .rodata,"a",@progbits\n', HEADER + ".Lfunc_end0:\n"):
            source = header + "cmpi.l #0,%d1\n"
            self.assertEqual(rewrite(source), (source, {}))
        self.assertEqual(rewrite(HEADER + "adda.l #4,%sp\n", {".text.example"})[1], {})

    def test_assembly_is_opaque(self):
        for text, ir in (("#APP", ""), (";APP", ""), ("(%pc)", ""), (".LJTI3_0", ""),
                         ("", 'call void asm sideeffect "nop", ""()'),
                         ("", 'module asm "nop"')):
            source = HEADER + "cmpi.l #0,%d1\n" + text
            asm, data, report = compact(source, b"", b"old", None, None, ir)
            self.assertEqual((asm, data), (source, b"old"))
            self.assertIn(report["status"], ("unsupported", "inline-asm"))

    def test_guard_rejection(self):
        source = HEADER + "cmpi.l #0,%d1\n"
        with patch("compact68.Object") as obj:
            obj.return_value.sh = []
            def refuse(asm):
                raise ValueError("refus du contrôle")
            asm, data, report = compact(source, b"", b"old", None, refuse, "")
            self.assertEqual((asm, data, report["status"]), (source, b"old", "retained"))

    def test_elf(self):
        class Elf:
            names = ["", ".text.example", ".rodata", ".rela.text.example"]

            def __init__(self, size=6, data=b"abc", addend=0):
                self.sh = [(0, 0, 0, 0, 0, 0, 0, 0), (0, 1, 6, 0, 0, size, 0, 0),
                           (0, 1, 2, 0, 0, len(data), 0, 0), (0, 4, 0, 0, 0, 12, 4, 1)]
                self.syms = {4: [("example", 1, 0, size, 2, 0)]}
                self.payloads = [b"", bytes(size), data, b"\0"*7 + b"\1" + addend.to_bytes(4, "big")]

            def contents(self, index):
                return self.payloads[index]

        self.assertEqual(audit(Elf(), Elf(4)), dict(before=6, after=4, sections=1))
        for candidate in (Elf(), Elf(8), Elf(4, b"xyz"), Elf(4, addend=2)):
            with self.assertRaises(Keep):
                audit(Elf(), candidate)
