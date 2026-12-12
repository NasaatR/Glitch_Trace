"""Offline regression checks for build inputs and benchmark comparisons."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from compare_benchmarks import compare, load


class BuildChecks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.capture = Path(tmp.name) / "measurements.jsonl"
        self.row = dict(case="sample", width=1920, height=1080, blur=0, repeats=7,
                        mask_median_ms=1.5, render_median_ms=4.0, regions=15,
                        output_hash="0123456789abcdef")

    def read_rows(self, *rows):
        self.capture.write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return load(self.capture)

    def test_compare_verifies_output_and_capture_conditions_before_timing(self):
        base = self.read_rows(self.row)
        faster = self.read_rows(dict(self.row, render_median_ms=2.0))
        self.assertIn("2.00x", compare(base, faster)[0])
        for key in ["case", "width", "height", "repeats", "regions", "blur", "output_hash"]:
            with self.subTest(key=key):
                bad = dict(self.row)
                bad[key] = {"output_hash": "0"*16, "case": "different"}.get(key, 9)
                with self.assertRaises(ValueError):
                    compare(base, self.read_rows(bad))

    def test_extended_runs_require_two_matching_mask_hashes(self):
        row = dict(self.row, mask_hash="c9ee056a67b04858")
        extended = self.read_rows(row)
        self.assertTrue(compare(extended, extended))
        for bad in (self.row, dict(row, mask_hash="1"*16), dict(row, mask_hash=None),
                    dict(row, mask_hash=1234567890123456)):
            with self.assertRaises(ValueError):
                compare(extended, self.read_rows(bad))

    def test_invalid_times_duplicates_and_empty_files_are_rejected(self):
        for rows in [[], [self.row, self.row]] + [
            [dict(self.row, mask_median_ms=t)] for t in (0, -1, float("nan"), float("inf"))
        ]:
            with self.assertRaises(ValueError):
                self.read_rows(*rows)

    def test_required_offline_sources_are_in_the_checkout(self):
        self.assertTrue((ROOT / "src/bin/glitchtrace-diagnostics.rs").is_file())
        acorn = ROOT / "tools/es3/acorn/dist/acorn.js"
        self.assertEqual(hashlib.sha256(acorn.read_bytes().replace(b"\r\n", b"\n")).hexdigest(),
                         "fdb08546776ec6228b03e8d02b40d4ab3255bae5f401adba7ff5dad927ac5c9c")


if __name__ == "__main__":
    unittest.main()
