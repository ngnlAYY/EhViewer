"""Regression tests for the owner coverage gate."""

import contextlib
import copy
import io
import json
import tempfile
import unittest
from pathlib import Path

from scripts import check_coverage as coverage

ROOT = Path(__file__).resolve().parents[2]
OWNER = coverage.OWNERS[0]


def report(owner=OWNER, count=100, covered=95):
    return {
        "data": [
            {
                "files": [
                    {
                        "filename": "/project/" + owner,
                        "summary": {
                            name: {"count": count, "covered": covered, "percent": 100}
                            for name in ("lines", "functions")
                        },
                    }
                ]
            }
        ]
    }


class CoverageTest(unittest.TestCase):
    def test_owners_are_unique_existing_production_files(self):
        self.assertEqual(len(coverage.OWNERS), len(set(coverage.OWNERS)))
        for owner in coverage.OWNERS:
            with self.subTest(owner=owner):
                self.assertTrue((ROOT / owner).is_file())
                self.assertRegex(owner, r"^(crates|apps)/ehviewer[a-z-]*/src/")
                self.assertNotRegex(owner, r"(^|/)tests?(\.rs|/)")

    def test_exact_threshold_passes(self):
        self.assertEqual(coverage.check(report(), OWNER), {"lines": 95, "functions": 95})
        self.assertEqual(coverage.check(report(count=7, covered=7), OWNER), {"lines": 100, "functions": 100})

    def test_each_metric_is_checked_and_reported_percent_ignored(self):
        for name in ("lines", "functions"):
            data = report()
            data["data"][0]["files"][0]["summary"][name]["covered"] = 94
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, name):
                coverage.check(data, OWNER)

    def test_missing_duplicate_and_similar_paths_fail(self):
        duplicate = report()
        duplicate["data"][0]["files"].append(copy.deepcopy(duplicate["data"][0]["files"][0]))
        similar = report()
        similar["data"][0]["files"][0]["filename"] = "/project/not" + OWNER
        for value in ({"data": []}, duplicate, similar):
            with self.subTest(data=value), self.assertRaisesRegex(ValueError, "exactly one"):
                coverage.check(value, OWNER)

    def test_relative_and_windows_paths_match(self):
        for name in (OWNER, "./" + OWNER, "C:\\project\\" + OWNER.replace("/", "\\")):
            data = report()
            data["data"][0]["files"][0]["filename"] = name
            self.assertEqual(coverage.check(data, OWNER)["lines"], 95)

    def test_unknown_owner_and_invalid_counts_fail(self):
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            coverage.check(report(), "crates/ehviewer-ui/src/not_an_owner.rs")
        for count, covered in ((0, 0), (3, 4), (4, -1), (True, 1), (4, False)):
            with self.subTest(count=count, covered=covered), self.assertRaisesRegex(ValueError, "invalid"):
                coverage.check(report(count=count, covered=covered), OWNER)

    def test_main_checks_every_owner(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "coverage.json"
            files = [report(owner)["data"][0]["files"][0] for owner in coverage.OWNERS]
            path.write_text(json.dumps({"data": [{"files": files}]}), encoding="utf-8")
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                self.assertEqual(coverage.main([str(path)]), 0)
                files[-1]["summary"]["lines"]["covered"] = 10
                path.write_text(json.dumps({"data": [{"files": files}]}), encoding="utf-8")
                self.assertEqual(coverage.main([str(path)]), 1)
                self.assertEqual(coverage.main([str(Path(directory) / "missing.json")]), 1)
            self.assertIn(f"{len(coverage.OWNERS) - 1}/{len(coverage.OWNERS)} owners", output.getvalue())


if __name__ == "__main__":
    unittest.main()
