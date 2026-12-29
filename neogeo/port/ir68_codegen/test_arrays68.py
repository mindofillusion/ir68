"""Contrats des boucles sur tableaux. À exécuter uniquement sur SER5."""
import unittest

import llvmlite.binding as llvm

from arrays68 import kernel, recognize
from lower import Keep


OFFSET = """
define void @f(ptr noalias nocapture noundef align 2 dereferenceable(256) %a,
               i16 noundef zeroext %k) {
entry:
  br label %body
body:
  %i = phi i32 [ 0, %entry ], [ %next, %body ]
  %addr = getelementptr inbounds i16, ptr %a, i32 %i
  %v = load i16, ptr %addr, align 2
  %s = add i16 %v, %k
  store i16 %s, ptr %addr, align 2
  %next = add i32 %i, 1
  %stop = icmp eq i32 %next, 128
  br i1 %stop, label %done, label %body
done:
  ret void
}
"""

SUM = """
define noundef zeroext i16 @f(ptr noalias nocapture noundef readonly align 2 dereferenceable(128) %a) {
entry:
  br label %body
done:
  ret i16 %s
body:
  %i = phi i32 [ 0, %entry ], [ %next, %body ]
  %acc = phi i16 [ %s, %body ], [ 0, %entry ]
  %addr = getelementptr inbounds i16, ptr %a, i32 %i
  %v = load i16, ptr %addr, align 2
  %s = add i16 %acc, %v
  %next = add i32 %i, 1
  %stop = icmp eq i32 %next, 64
  br i1 %stop, label %done, label %body
}
"""

EXPAND = """
define void @f(ptr noalias nocapture noundef readonly align 1 dereferenceable(256) %a,
               ptr noalias nocapture noundef readonly align 2 dereferenceable(512) %table,
               ptr noalias nocapture noundef writeonly align 2 dereferenceable(512) %out) {
entry:
  br label %body
body:
  %i = phi i32 [ 0, %entry ], [ %next, %body ]
  %src = getelementptr inbounds i8, ptr %a, i32 %i
  %v = load i8, ptr %src
  %idx = zext i8 %v to i32
  %ptr = getelementptr inbounds i16, ptr %table, i32 %idx
  %value = load i16, ptr %ptr, align 2
  %dst = getelementptr inbounds i16, ptr %out, i32 %i
  store i16 %value, ptr %dst, align 2
  %next = add i32 %i, 1
  %stop = icmp eq i32 %next, 256
  br i1 %stop, label %done, label %body
done:
  ret void
}
"""


def parse(source):
    with llvm.create_context() as ctx, llvm.parse_assembly(source, context=ctx) as module:
        module.verify()
        return recognize(module.get_function("f"))


class Arrays(unittest.TestCase):
    def reject(self, source, changes):
        for old, new in changes:
            with self.subTest(old=old, new=new):
                self.assertIn(old, source)
                with self.assertRaises(Keep):
                    parse(source.replace(old, new, 1))

    def test_three_loops(self):
        self.assertEqual(parse(OFFSET), ("offset", 128))
        self.assertEqual(parse(SUM), ("sum", 64))
        self.assertEqual(parse(EXPAND), ("expand", 256))

    def test_control(self):
        self.reject(OFFSET, [
            ("[ 0,", "[ 1,"), ("add i32 %i, 1", "add i32 %i, 2"),
            ("icmp eq", "icmp ne"), ("eq i32 %next", "eq i32 %i"),
            ("label %done, label %body", "label %body, label %done"),
            ("next, 128", "next, 0"), ("define void", "define fastcc void"),
        ])
        with self.assertRaises(Keep):
            parse("declare void @side()\n" + OFFSET.replace("entry:", "entry:\n  call void @side()"))

    def test_access(self):
        self.reject(OFFSET, [
            ("load i16", "load volatile i16"), ("store i16", "store volatile i16"),
            ("load i16, ptr %addr", "load atomic i16, ptr %addr monotonic"),
            ("inbounds i16", "inbounds i8"), ("store i16 %s", "store i16 %v"),
            ("ptr %addr, align", "ptr %a, align"), ("add i16", "sub i16"),
            ("add i16", "add nsw i16"), ("align 2", "align 1"),
        ])

    def test_sum(self):
        self.reject(SUM, [
            ("ret i16 %s", "ret i16 %acc"), ("zeroext", "signext"),
            ("[ 0, %entry ]\n  %addr", "[ 1, %entry ]\n  %addr"),
            ("add i16 %acc", "add i16 %v"),
        ])

    def test_index(self):
        self.reject(EXPAND, [
            ("zext", "sext"), ("noalias ", ""), ("(512)", "(510)"),
            ("%table, i32 %idx", "%table, i32 %i"),
            ("%out, i32 %i", "%out, i32 %idx"),
            ("load i8", "load volatile i8"), ("inbounds i8", "inbounds i16"),
        ])

    def test_limits(self):
        for n in (1, 127, 128, 129, 65535, 65536, 65537):
            source = OFFSET.replace("(256)", f"({2*n})").replace("next, 128", f"next, {n}")
            if n > 65536:
                with self.assertRaises(Keep):
                    parse(source)
            else:
                self.assertEqual(parse(source), ("offset", n))
        self.assertIn("moveq #-1,d1", kernel("sum", 65536, True)[0])
        self.assertIn("moveq #0,d1", kernel("sum", 65536, False)[0])

    def test_counter_and_estimate(self):
        asm, cycles = kernel("offset", 128, True)
        self.assertIn("dbra d1,again", asm)
        self.assertEqual(cycles, 2868)
        asm, cycles = kernel("offset", 128, False)
        self.assertIn("bne.s again", asm)
        self.assertEqual(cycles, 3378)
