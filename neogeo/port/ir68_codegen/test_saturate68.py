"""Vérification des signatures, bornes et flux reconnus. Banc SER5."""
import unittest
import llvmlite.binding as llvm

from lower import Keep
from saturate68 import recognize

SIGNED = """
declare i32 @llvm.smin.i32(i32, i32)
declare i32 @llvm.smax.i32(i32, i32)
define noundef signext i16 @f(i32 noundef %x) {
  %top = call i32 @llvm.smin.i32(i32 %x, i32 32767)
  %val = call i32 @llvm.smax.i32(i32 %top, i32 -32768)
  %r = trunc nsw i32 %val to i16
  ret i16 %r
}
"""

UNSIGNED = """
declare i16 @llvm.umin.i16(i16, i16)
define noundef zeroext i8 @f(i16 noundef signext %x) {
  %neg = icmp slt i16 %x, 0
  %val = tail call i16 @llvm.umin.i16(i16 %x, i16 255)
  %byte = trunc nuw i16 %val to i8
  %r = select i1 %neg, i8 0, i8 %byte
  ret i8 %r
}
"""

ARITHMETIC = """
declare i32 @llvm.ssub.sat.i32(i32, i32)
define noundef i32 @f(i32 noundef %x, i32 noundef %y) {
  %r = call i32 @llvm.ssub.sat.i32(i32 %x, i32 %y)
  ret i32 %r
}
"""


def parse(source):
    with llvm.create_context() as ctx, llvm.parse_assembly(source, context=ctx) as m:
        m.verify()
        return recognize(m.get_function("f"))


class Saturation(unittest.TestCase):
    def reject(self, source, variants):
        for old, new in variants:
            with self.subTest(old=old, new=new):
                self.assertIn(old, source)
                with self.assertRaises(Keep):
                    parse(source.replace(old, new))

    def test_signed_bounds(self):
        self.assertEqual(parse(SIGNED), "i32_to_i16")
        self.reject(SIGNED, [("32767", "32766"), ("-32768", "-32767"),
                             ("i32 %top,", "i32 %x,"), ("%val to", "%top to"),
                             ("signext", "zeroext"), ("smax", "umax")])

    def test_negative_values(self):
        self.assertEqual(parse(UNSIGNED), "i16_to_u8")
        self.reject(UNSIGNED, [("slt", "ult"), ("%x, 0", "%x, -1"), ("255", "254"),
                               ("i8 0,", "i8 1,"), ("i8 0, i8 %byte", "i8 %byte, i8 0"),
                               ("signext", "zeroext"), ("umin", "smin")])

    def test_intrinsic_and_order(self):
        self.assertEqual(parse(ARITHMETIC), "sub_i32")
        self.assertEqual(parse(ARITHMETIC.replace("ssub", "sadd")), "add_i32")
        self.reject(ARITHMETIC, [("ssub", "usub"), ("ssub.sat", "smax"),
                                 ("i32 %x, i32 %y", "i32 %y, i32 %x"),
                                 ("ret i32 %r", "ret i32 %x"),
                                 ("define noundef", "define fastcc noundef")])

    def test_extra_effect(self):
        source = "declare void @observe()\n" + SIGNED.replace(
            "ret i16 %r", "call void @observe()\n  ret i16 %r")
        with self.assertRaises(Keep):
            parse(source)
