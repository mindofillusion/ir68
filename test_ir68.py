"""Standalone checks. The external assembler and Rust toolchain are optional."""

import json
from pathlib import Path
import tempfile
import unittest
from ir23c import emit, BudgetError, product

SOURCE = Path(__file__).parent / "examples" / "ports.ll"


class CompilerTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_examples(self):
        info = emit(SOURCE, self.root, assemble=False)
        self.assertEqual(len(info["functions"]), 8)
        self.assertFalse(info["skipped"])
        self.assertEqual(json.loads((self.root / "abi.json").read_bytes()), info)
        self.assertFalse(list(self.root.glob("*.bin")))
        code = (self.root / "routines.inc").read_text()
        self.assertEqual(code.count("jsr (a2)"), 18)
        self.assertEqual(code.count("ir68_visible:"), 1)
        self.assertEqual(info["functions"]["visible"]["source_alignment"], 2)

    def test_budget(self):
        for limit, selected in ((48, "speed"), (82, "size")):
            options = {"dial_art": {"cycles": limit}}
            data = emit(
                SOURCE, self.root, profile="auto", assemble=False, budget=options
            )
            result = data["functions"]["dial_art"]
            self.assertEqual(result["budget"]["selected"], selected)
            self.assertEqual(result["budget"]["slack"], 0)
            self.assertIn("X preserved", result["ccr"])
        with self.assertRaises(BudgetError):
            emit(
                SOURCE, self.root, assemble=False, budget={"visible": {"cycles": 10000}}
            )

    def test_required_entry(self):
        with self.assertRaises(ValueError):
            emit(SOURCE, self.root, entries=["missing"], assemble=False)

    def test_incompatible_inputs(self):
        raw = SOURCE.read_text()
        changes = [
            ('target triple = "m68k"', 'target triple = "x86_64"'),
            ("readonly align 2", "readonly align 1"),
            ("icmp ugt i16", "icmp uge i16"),
            ("sub i16 %_9.i", "add i16 %_9.i"),
            ("dereferenceable(216)", "dereferenceable(200)"),
            ("load i16", "load volatile i16"),
            ("nonnull readonly", "readonly"),
        ]
        for pattern, replacement in changes:
            with self.subTest(pattern=pattern):
                self.assertIn(pattern, raw)
                path = self.root / "variant.ll"
                path.write_text(raw.replace(pattern, replacement, 1))
                with self.assertRaises(ValueError):
                    emit(path, self.root, entries=["visible"], assemble=False)

    def test_beam_boundaries(self):
        ports = emit(SOURCE, self.root, assemble=False)["functions"]
        for name, limits in {
            "reserve_window": (194, 198),
            "congested_window": (198, 220),
            "hold_window": (242, 264),
            "dial_window": (236, 249),
        }.items():
            f = ports[name]
            self.assertEqual((f["start"], f["end"]), limits)
            self.assertEqual((f["cycles"]["minimum"], f["cycles"]["maximum"]), (56, 58))

    def test_product_never_exceeds_unsigned_multiply(self):
        for k in range(65536):
            _, cycles = product(k, "speed")
            self.assertLessEqual(cycles, 42 + 2 * k.bit_count())


if __name__ == "__main__":
    unittest.main()
