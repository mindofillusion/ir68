import itertools
import json
from pathlib import Path
import struct
import tempfile
import unittest

from lekktor68 import configure, counts, rust_plan, splits
from raytree68 import emit_tree
from compiler import emit_options
from plane_uv68 import macros


class Lekktor(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.table = self.root / "table"
        self.profile = self.root / "profile"

    def test_optional_outputs(self):
        obj = self.root / "example.o"
        uv = obj.with_suffix(".uv64.inc")
        manifest = obj.with_suffix(".lekktor.json")
        plan = rust_plan(record=True)[2]
        uv.write_text(macros())
        emit_options(obj, True, plan)
        self.assertIn(".macro ir68_uv64_origin", uv.read_text())
        self.assertTrue(json.loads(manifest.read_text())["recording"])
        emit_options(obj, False, rust_plan()[2])
        self.assertFalse(uv.exists())
        self.assertFalse(json.loads(manifest.read_text())["recording"])
        emit_options(obj, False, None)
        self.assertFalse(manifest.exists())

    def test_keep_manual_outputs_and_links(self):
        obj = self.root / "example.o"
        for suffix, enabled, plan in [(".uv64.inc", True, None),
                                      (".lekktor.json", False, rust_plan()[2])]:
            path = obj.with_suffix(suffix)
            path.write_bytes(b"manual")
            for link in (False, True):
                if link:
                    path.unlink()
                    path.symlink_to(self.table)
                emit_options(obj, False, None)
                with self.assertRaises(FileExistsError):
                    emit_options(obj, enabled, plan)
                if link:
                    self.assertTrue(path.is_symlink())
                    self.assertFalse(self.table.exists())
                else:
                    self.assertEqual(path.read_bytes(), b"manual")

    def record(self, values):
        self.profile.write_bytes(struct.pack(f">{len(values)}I", *values))

    def test_domain(self):
        self.table.write_bytes(bytes([7, 0, 7, 255, 3]))
        self.record([9, 0, 0, 10, 0, 0, 0, 9] + [0]*248)
        flags, path, info = configure(self.table, self.profile, False, self.root)
        self.assertIn('ir68_tag="255"', flags)
        self.assertNotIn('ir68_tag="1"', flags)
        self.assertEqual(info["order"], [3, 0, 7])
        self.assertEqual(info["tags"], [0, 3, 7, 255])
        self.assertIn("[7, 0, 7, 255, 3]", Path(path).read_text())
        flags, source, info = rust_plan(profile=self.profile)
        self.assertFalse(flags)
        self.assertNotIn("SELECTORS", source)
        self.assertNotIn("fn hit", source)
        self.assertEqual(info["tags"], list(range(256)))
        flags, source, _ = rust_plan(record=True)
        self.assertIn("ir68_record", flags)
        self.assertIn("fn hit", source)

    def test_invalid(self):
        self.table.write_bytes(b"")
        with self.assertRaises(ValueError):
            rust_plan(self.table)
        self.table.write_bytes(b"\x01")
        self.record([1] + [0]*255)
        with self.assertRaises(ValueError):
            rust_plan(self.table, self.profile)
        with self.assertRaises(ValueError):
            rust_plan(profile=self.profile, record=True)
        for size in (0, 255, 257):
            self.record([1]*size)
            with self.assertRaises(ValueError):
                counts(self.profile, 256)
        with self.assertRaises(ValueError):
            splits([-1, 0], 1, 2)

    def test_rays(self):
        for n in (1, 2, 6, 15, 62, 79, 126, 127):
            self.record([0xffffffff] + [0]*(n-1))
            for lo, hi in {(1, n), (n, n), (min(n, 3), max(min(n, 3), n-3))}:
                code = emit_tree(n+1, profile=self.profile, window=(lo, hi))
                lines = code.splitlines()
                labels = {s[:-1]: i+1 for i, s in enumerate(lines) if s.endswith(":")}
                for hit in range(1, n+1):
                    pc = depth = 0
                    while lines[pc].startswith(" move.w "):
                        mid = int(lines[pc+1].split()[1].split("(")[0]) // 8
                        pc = labels[lines[pc+6].split()[1]] if mid < hit else pc+7
                        depth += 1
                    self.assertLessEqual(depth, (hi-lo).bit_length())
                    self.assertEqual(lines[pc], f" moveq #{min(hi, max(lo, hit))},%d2")

    def test_counters(self):
        for addr in (0xffffe, 0x100001, 0x10fffa):
            with self.assertRaises(ValueError):
                emit_tree(3, counters=addr)
        for win in ((0, 1), (2, 1), (1, 3)):
            with self.assertRaises(ValueError):
                emit_tree(3, window=win)
        with self.assertRaises(ValueError):
            emit_tree(3, counters=0x100000, profile=self.profile)
        s = emit_tree(3, counters=0x10fff8)
        self.assertEqual(s.count("addq.l"), 2)
        self.assertIn("#1,0x10fffc", s)

    def test_optimal(self):
        def brute(w, depth):
            if len(w) == 1:
                return 0
            if depth == 0:
                return float("inf")
            return sum(w) + min(brute(w[:k], depth-1) + brute(w[k:], depth-1)
                                for k in range(1, len(w)))
        for w in itertools.product((0, 1, 7), repeat=5):
            cuts = splits(w, 1, 5)
            cost = sum(sum(w[lo-1:hi]) for lo, hi in cuts)
            self.assertEqual(cost, brute(w, 3))
        self.assertEqual(splits([100, 0, 1, 1, 0], 2, 4)[2, 4], 2)
