"""Vérifier la forme et les chemins du polynôme de transition."""
import unittest

import llvmlite.binding as llvm
from ease68 import recognize
from lower import Keep


IR = """define dso_local noundef zeroext i16 @curve(i16 noundef zeroext %x) unnamed_addr #0 {
start:
  %high = icmp ugt i16 %x, 255
  br i1 %high, label %end, label %body
body:
  %t = zext i16 %x to i32
  %q = mul i32 %t, %t
  %d = shl i32 %t, 1
  %k = sub i32 768, %d
  %p = mul i32 %q, %k
  %b = add i32 %p, 32768
  %s = lshr i32 %b, 16
  %r = trunc i32 %s to i16
  br label %end
end:
  %value = phi i16 [ %r, %body ], [ 256, %start ]
  ret i16 %value
}
attributes #0 = { nounwind }
"""


def recognize_ir(text):
    with llvm.create_context() as context, llvm.parse_assembly(text, context=context) as module:
        module.verify()
        return recognize(module.get_function("curve"))


class Easing(unittest.TestCase):
    def reject(self, changes):
        for old, new in changes:
            with self.subTest(old=old, new=new):
                self.assertIn(old, IR)
                self.assertRaises(Keep, recognize_ir, IR.replace(old, new))

    def test_bits(self):
        self.assertEqual(recognize_ir(IR), 8)
        q10 = IR.replace("255", "1023").replace("256", "1024").replace(" 768,", " 3072,")
        self.assertEqual(recognize_ir(q10.replace("32768", "524288").replace("%b, 16", "%b, 20")), 10)

    def test_paths(self):
        self.reject([("ugt", "sgt"), ("255", "254"), ("256", "255"),
                     ("%end, label %body", "%body, label %end"),
                     ("%high, label", "true, label"), ("%r, %body", "%x, %body"),
                     ("ret i16 %value", "ret i16 %x")])

    def test_polynomial(self):
        self.reject([(" 768,", " 767,"), ("32768", "32767"), ("%b, 16", "%b, 17"),
                     ("zext", "sext"), ("%t, 1", "%t, 2"), ("%q, %k", "%q, %t"),
                     ("trunc i32 %s", "trunc i32 %q"), ("lshr", "ashr")])

    def test_abi(self):
        self.reject([("zeroext", "signext"), ("nounwind", "nounwind naked"),
                     ("dso_local", "dso_local fastcc"),
                     ("ret i16", 'call void asm sideeffect "", ""()\n  ret i16')])


if __name__ == "__main__":
    unittest.main()
