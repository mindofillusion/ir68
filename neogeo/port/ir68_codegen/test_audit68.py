"""Régressions pour l'analyse des objets déjà compilés dans les rlib."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from audit68 import audit, findings, functions


SAMPLE = """Disassembly of section .text.reserve:

00000000 <reserve>:
  40: subw %d6,%d0
  42: movew %d5,%d7
  44: bcss 48 <reserve+0x48>
  46: movew %d6,%d7
  48: movew %d1,%d0
  ce: btst %d1,%d2
  d0: movew %d0,%d1
  d2: bnes c0 <reserve+0xc0>
"""


def scan(text):
    return [(symbol, item) for symbol, code in functions(text) for item in findings(code)]


class Audit(unittest.TestCase):
    def test_mask_and_index(self):
        (first, carry), (second, zero) = scan(SAMPLE)
        self.assertEqual((first, second), ("reserve", "reserve"))
        self.assertEqual(carry, dict(kind="constant_branch", producer=64, move=66,
                                     pc=68, op="subw", condition="cs"))
        self.assertEqual(zero["kind"], "flags_replaced")
        self.assertEqual((zero["op"], zero["condition"]), ("btst", "ne"))

    def test_neutral_copies(self):
        code = SAMPLE.split("  ce:")[0]
        for op in ("moveal %d5,%a0", "moveml %sp@(8),%d2", "lea %a0@(2),%a1"):
            self.assertEqual(scan(code.replace("movew %d5,%d7", op)), [])
        between = code.replace("  44:", "  43: moveml %sp@(8),%d2\n  44:")
        self.assertEqual(scan(between)[0][1]["kind"], "constant_branch")

    def test_control_flow(self):
        code = SAMPLE.split("  ce:")[0]
        for extra in ("  43: cmpiw #0,%d2", "  43: tstl %d7", "  43: jsr 0",
                      "  43: rts", "00000044 <other>:", " ..."):
            self.assertEqual(scan(code.replace("  44:", extra+"\n  44:")), [])
        for target in ("42", "44"):
            other = code + f"  50: braw {target} <reserve+0x{target}>\n"
            self.assertEqual(scan(other), [])

    def test_stack(self):
        code = """00000000 <reserve>:
   6: moveml %d2-%d7,%sp@(12)
  28: moveml %d0,%sp@(8)
  74: moveml %d7,%sp@(10)
"""
        self.assertEqual([x["offsets"] for _, x in scan(code)], [[8, 10], [12, 10]])
        self.assertEqual(scan(code.replace("@(10)", "@(4)")), [])
        self.assertEqual(scan(code.replace("  74:", "  70: addal #16,%sp\n  74:")), [])
        self.assertEqual(scan(code.replace("%d7,%sp@(10)", "%sp@(10),%d7")), [])

    def test_multiple_units(self):
        obj = b"\x7fELF\x01\x02"+bytes(10)+b"\x00\x01\x00\x04"
        with tempfile.TemporaryDirectory() as tmp:
            lib = Path(tmp)/"sample.rlib"
            lib.touch()
            with patch("audit68.subprocess.check_output",
                       side_effect=["lib.rmeta\na.o\nb.o\n", obj, SAMPLE, obj, SAMPLE]):
                result = audit(lib, Path(tmp))
            self.assertEqual(result["members"], 2)
            self.assertEqual(result["symbols"], 2)
            self.assertEqual([x["member"] for x in result["findings"]], ["a.o"]*2+["b.o"]*2)

    def test_reject_ambiguous_or_unsupported(self):
        with tempfile.TemporaryDirectory() as tmp:
            lib = Path(tmp)/"sample.rlib"
            lib.touch()
            for replies in [["lib.rmeta\n"], ["a.o\na.o\n"], ["../a.o\n"], ["a.o\n", b"wrong"]]:
                with patch("audit68.subprocess.check_output", side_effect=replies):
                    self.assertRaises(ValueError, audit, lib, Path(tmp))


if __name__ == "__main__":
    unittest.main()
