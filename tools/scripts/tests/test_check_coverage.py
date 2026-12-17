"""Regression tests for the owner coverage gate."""

import contextlib
import copy
import io
import json
import tempfile
import unittest
from pathlib import Path

from tools.scripts import check_coverage as coverage

ROOT = Path(__file__).resolve().parents[3]
OWNER = "rust/crates/ehviewer-demo/src/rule/mod.rs"


def record(owner=OWNER, count=100, covered=95):
    return {
        "filename": "/project/" + owner,
        "summary": {
            name: {"count": count, "covered": covered, "percent": 100}
            for name in ("lines", "functions")
        },
    }


def report(*files):
    return {"data": [{"files": list(files) or [record()]}]}


def tree(directory, files):
    root = Path(directory)
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return root


class CoverageTest(unittest.TestCase):
    def test_exempt_files_are_existing_production_sources(self):
        for path, reason in coverage.EXEMPT.items():
            with self.subTest(path=path):
                self.assertIn(path, coverage.sources())
                self.assertTrue(reason)

    def test_owners_are_sources_with_a_function_or_a_record(self):
        with tempfile.TemporaryDirectory() as directory:
            root = tree(directory, {
                OWNER: "pub fn rule() {}\n#[cfg(test)]\nmod support;\n",
                "rust/crates/ehviewer-demo/src/lib.rs": "pub mod rule;\n",
                "rust/crates/ehviewer-demo/src/types.rs": "pub struct Kept;\n",
                "rust/crates/ehviewer-demo/src/port.rs": "pub trait Port {\n    fn read(&self, at: [u8; 2]) -> u8;\n}\n",
                "rust/crates/ehviewer-demo/src/rule/tests.rs": "fn case() {}\n",
                "rust/crates/ehviewer-demo/tests/flow.rs": "fn case() {}\n",
                "rust/crates/ehviewer-demo/src/only_tests.rs": "#[cfg(test)]\nmod tests { fn case() {} }\n",
                "rust/crates/ehviewer-demo/src/rule/support.rs": "pub fn replay() {}\n",
                "rust/apps/ehviewer/src/lib.rs": "pub fn run() {}\n",
            })
            self.assertEqual(coverage.owners(report(record("x/y.rs")), root), ["rust/apps/ehviewer/src/lib.rs", OWNER])
            with_record = report(record("rust/crates/ehviewer-demo/src/types.rs"))
            self.assertIn("rust/crates/ehviewer-demo/src/types.rs", coverage.owners(with_record, root))

    def test_exempt_sources_are_not_owners(self):
        exempt = next(iter(coverage.EXEMPT))
        with tempfile.TemporaryDirectory() as directory:
            root = tree(directory, {exempt: "fn main() {}\n"})
            self.assertEqual(coverage.owners(report(record(exempt)), root), [])

    def test_exact_threshold_passes(self):
        self.assertEqual(coverage.check(report(), OWNER), {"lines": 95, "functions": 95})
        self.assertEqual(coverage.check(report(record(count=7, covered=7)), OWNER), {"lines": 100, "functions": 100})

    def test_each_metric_is_checked_and_reported_percent_ignored(self):
        for name in ("lines", "functions"):
            data = report()
            data["data"][0]["files"][0]["summary"][name]["covered"] = 94
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, name):
                coverage.check(data, OWNER)

    def test_missing_duplicate_and_similar_paths_fail(self):
        duplicate = report()
        duplicate["data"][0]["files"].append(copy.deepcopy(duplicate["data"][0]["files"][0]))
        similar = report(record("not" + OWNER))
        for value in ({"data": []}, duplicate, similar):
            with self.subTest(data=value), self.assertRaisesRegex(ValueError, "exactly one"):
                coverage.check(value, OWNER)

    def test_relative_and_windows_paths_match(self):
        for name in (OWNER, "./" + OWNER, "C:\\project\\" + OWNER.replace("/", "\\")):
            data = report()
            data["data"][0]["files"][0]["filename"] = name
            self.assertEqual(coverage.check(data, OWNER)["lines"], 95)

    def test_invalid_counts_fail(self):
        for count, covered in ((0, 0), (3, 4), (4, -1), (True, 1), (4, False)):
            with self.subTest(count=count, covered=covered), self.assertRaisesRegex(ValueError, "invalid"):
                coverage.check(report(record(count=count, covered=covered)), OWNER)

    def test_main_checks_every_owner(self):
        with tempfile.TemporaryDirectory() as directory:
            root = tree(directory, {OWNER: "pub fn rule() {}\n", "rust/crates/ehviewer-demo/src/lib.rs": "pub fn run() {}\n"})
            path = root / "coverage.json"
            files = [record(OWNER), record("rust/crates/ehviewer-demo/src/lib.rs")]
            path.write_text(json.dumps(report(*files)), encoding="utf-8")
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                self.assertEqual(coverage.main([str(path)], root), 0)
                files[-1]["summary"]["lines"]["covered"] = 10
                path.write_text(json.dumps(report(*files)), encoding="utf-8")
                self.assertEqual(coverage.main([str(path)], root), 1)
                path.write_text(json.dumps(report(files[0])), encoding="utf-8")
                self.assertEqual(coverage.main([str(path)], root), 1)
                self.assertEqual(coverage.main([str(root / "missing.json")], root), 1)
            self.assertIn("1/2 owners", output.getvalue())


if __name__ == "__main__":
    unittest.main()
