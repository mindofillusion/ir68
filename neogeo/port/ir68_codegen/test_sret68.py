"""Cas de refus et conservation du cadre d'appel Rust sur le MC68000."""
import struct
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from sret68 import VERSION, argument, fixed_frame, pops_hidden, restore, verify_object


NAME = "_ZN5crate3foo17h0123456789abcdefE"
IR = f'''target triple = "m68k-unknown-linux-gnu"
declare dso_local void @{NAME}(ptr sret([8 x i8]) align 2)
define dso_local i32 @caller(i32 %x) {{
  call void @{NAME}(ptr nonnull sret([8 x i8]) %p)
  ret i32 1
}}
'''
PROLOGUE = "suba.l #44, %sp\nlea (20,%sp), %a0\nmove.l %a0, (%sp)\n"
CALL = "jsr "+NAME+"\n"
FRAME = PROLOGUE + CALL + "move.l (20,%sp), %d0\nadda.l #44, %sp\nrts\n"
ASM = f'caller:\n{FRAME}.Lfunc_end0:\n.ident "{VERSION}"\n'
RESTORE = "\tsubq.l\t#4, %sp\n"
EXIT = [(0, "moveal %sp@,%a1"), (2, "addal #4,%sp"), (8, "movel %a1,%sp@"), (10, "rts")]


class Stack(unittest.TestCase):
    def run_pass(self, asm=ASM, ir=IR, proof=True):
        with patch("sret68.evidence", return_value={NAME: "a.rlib"} if proof else {}):
            return restore(asm, ir, [], None)

    def test_local_definition_opt_in(self):
        ir = IR.replace("declare dso_local", "define dso_local").replace(
            "align 2)", "align 2 %p) {\n  ret void\n}")
        with patch("sret68.evidence", return_value={NAME: "unit.o"}):
            self.assertEqual(restore(ASM, ir, [], None)[0], ASM)
            result, report = restore(ASM, ir, [], None, local="unit.o")
            self.assertEqual(result, ASM.replace(CALL, CALL+RESTORE))
            self.assertEqual(report["restored"][0]["stack_bytes"], 4)
            self.assertEqual(restore(ASM, ir.replace("define dso_local void", "define internal fastcc void"),
                                     [], None, local="unit.o")[0], ASM)
        with patch("sret68.evidence", return_value={}):
            result, report = restore(ASM, ir, [], None, local="unit.o")
            self.assertEqual(result, ASM)
            self.assertEqual(report["skipped"][0]["reason"], "callee")

    def test_return_sequence(self):
        self.assertTrue(pops_hidden(EXIT))
        self.assertFalse(pops_hidden(EXIT + [(12, "rts")]))
        self.assertFalse(pops_hidden(EXIT + [(12, "jmp %a0@")]))
        self.assertFalse(pops_hidden(EXIT + [(12, "bras a <callee+0xa>")]))
        self.assertFalse(pops_hidden(EXIT + [(12, "bnes 14 <other>")]))
        self.assertFalse(pops_hidden([*EXIT[:2], (8, "movel %a0,%sp@"), EXIT[-1]]))
        self.assertFalse(pops_hidden([(0, "rts")]))
        self.assertFalse(pops_hidden([]))

    def test_unique_restore(self):
        out, report = self.run_pass()
        self.assertEqual(out, ASM.replace(CALL, CALL+RESTORE))
        self.assertEqual(report["skipped"], [])
        self.assertEqual(report["restored"][0]["stack_bytes"], 4)
        self.assertEqual(self.run_pass(out)[0], out)

    def test_no_proof(self):
        out, report = self.run_pass(proof=False)
        self.assertEqual(out, ASM)
        self.assertEqual(report["skipped"][0]["reason"], "callee")

    def test_mismatched_calls(self):
        twice = ASM.replace(CALL, CALL + PROLOGUE.split("\n", 1)[1] + CALL)
        out, report = self.run_pass(twice)
        self.assertEqual(out, twice)
        self.assertEqual([x["reason"] for x in report["skipped"]], ["calls", "calls"])
        for bad in (IR.replace("nonnull sret", "nonnull byval"), IR.replace("call void", "call fastcc void"),
                    IR.replace("8 x i8", "6 x i8", 1), IR.replace("dso_local void", "fastcc void")):
            self.assertEqual(self.run_pass(ir=bad)[0], ASM)

    def test_identifiers(self):
        quoted = IR.replace("@caller", '@"caller"').replace("@"+NAME, '@"'+NAME+'"')
        self.assertEqual(self.run_pass(ir=quoted)[0], ASM.replace(CALL, CALL+RESTORE))
        self.assertNotIn(RESTORE, self.run_pass(ASM.replace(NAME, "external_c"),
                                               IR.replace(NAME, "external_c"))[0])

    def test_frame(self):
        self.assertTrue(fixed_frame(FRAME))
        self.assertTrue(fixed_frame(FRAME.replace(
            "rts", "move.l (%sp), %a1\nadda.l #4, %sp\nmove.l %a1, (%sp)\nrts")))
        self.assertFalse(fixed_frame(FRAME.replace("#44", "#42", 1)))
        for op in ["move.l %d0, -(%sp)", "move.l (%sp)+, %d1", "move.l %a0, %sp",
                   "adda.l #4, %sp", "subq.l #4, %sp", "link %a6, #-4", "pea (%a0)",
                   "jmp (%a2)", "movem.l (%a1), %a0-%sp", "rts"]:
            self.assertFalse(fixed_frame(FRAME.replace(CALL, CALL+op+"\n")), op)

    def test_hidden_pointer(self):
        self.assertTrue(argument(PROLOGUE))
        for suffix in [".LBB0_1:", "jsr another", "beq .LBB0_1", "move.l #0, (%sp)"]:
            self.assertFalse(argument(PROLOGUE+suffix+"\n"))
        asm = ASM.replace("move.l %a0, (%sp)", "move.l %a0, (4,%sp)")
        out, report = self.run_pass(asm)
        self.assertEqual(out, asm)
        self.assertEqual(report["skipped"][0]["reason"], "frame")

    def test_final_object(self):
        action = dict(function="caller", callee=NAME)
        data = {1: bytes.fromhex("4eb9 00000000 598f 4e75"), 2: struct.pack(">IIi", 2, 257, 0)}
        obj = SimpleNamespace(sh=[(0, 0), (0, 1, 6), (0, 4, 0, 0, 0, 0, 3, 1)],
                              names=["", ".text.caller"], syms={3: [None, (NAME,)]},
                              contents=data.__getitem__)
        verify_object(obj, [action])
        with self.assertRaises(ValueError):
            verify_object(obj, [action, action])
        for bad in ["4eb9 00000000 4e71", "4eb9 00000000 598e", "4ef9 00000000 598f"]:
            data[1] = bytes.fromhex(bad)
            with self.assertRaises(ValueError):
                verify_object(obj, [action])
        data[1] = bytes.fromhex("4eb9 00000000 598f")
        for record in [(2, 258, 0), (2, 257, 4), (0, 257, 0), (3, 257, 0)]:
            data[2] = struct.pack(">IIi", *record)
            with self.assertRaises(ValueError):
                verify_object(obj, [action])

    def test_wrong_kit(self):
        with self.assertRaises(ValueError):
            self.run_pass(ASM.replace(VERSION, "rustc"))
        with self.assertRaises(ValueError):
            self.run_pass(ir=IR.replace("m68k", "arm"))


if __name__ == "__main__":
    unittest.main()
