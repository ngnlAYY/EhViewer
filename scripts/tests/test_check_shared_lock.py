"""Regression tests for the shared app/native Cargo.lock agreement check."""

import contextlib
import importlib
import io
import tempfile
import tomllib
import unittest
from pathlib import Path

shared = importlib.import_module("scripts.check_shared_lock")

REGISTRY = 'source = "registry+https://github.com/rust-lang/crates.io-index"'


def lock(sqlite="0.41.0", checksum="aa", extra=""):
    return f"""
version = 4

[[package]]
name = "ehviewer-database"
version = "0.1.0"

[[package]]
name = "ehviewer-preferences"
version = "0.1.0"

[[package]]
name = "ehviewer-signin"
version = "0.1.0"

[[package]]
name = "ehviewer-storage"
version = "0.1.0"
dependencies = ["ehviewer-database", "rusqlite"]

[[package]]
name = "rusqlite"
version = "0.44.0"
{REGISTRY}
checksum = "bb"
dependencies = ["libsqlite3-sys"]

[[package]]
name = "libsqlite3-sys"
version = "{sqlite}"
{REGISTRY}
checksum = "{checksum}"
{extra}
"""


class SharedLockTest(unittest.TestCase):
    def test_identical_closures_pass(self):
        self.assertEqual(shared.differences(tomllib.loads(lock()), tomllib.loads(lock())), [])

    def test_versions_differing_by_name_fail(self):
        found = shared.differences(tomllib.loads(lock()), tomllib.loads(lock(sqlite="0.42.0")))
        self.assertEqual(found, ["libsqlite3-sys: app 0.41.0, native 0.42.0"])

    def test_checksums_differing_fail(self):
        found = shared.differences(tomllib.loads(lock()), tomllib.loads(lock(checksum="cc")))
        self.assertEqual(found, ["libsqlite3-sys: source or checksum differs"])

    def test_names_in_one_closure_and_packages_outside_it_pass(self):
        app = lock(extra='dependencies = ["cc"]\n\n[[package]]\nname = "cc"\nversion = "1.6.0"')
        native = lock() + '\n[[package]]\nname = "egui"\nversion = "0.36.2"\n'
        self.assertEqual(shared.differences(tomllib.loads(app), tomllib.loads(native)), [])

    def test_versioned_dependencies_resolve_and_ambiguity_fails(self):
        two = '\n[[package]]\nname = "syn"\nversion = "2.0.117"\n\n[[package]]\nname = "syn"\nversion = "3.0.6"\n'
        table = shared.packages(tomllib.loads(lock() + two))
        self.assertEqual(shared.resolve("syn 2.0.117", table), ("syn", "2.0.117"))
        self.assertEqual(shared.resolve(f"syn 3.0.6 ({REGISTRY})", table), ("syn", "3.0.6"))
        for dependency in ("syn", "syn 9.9.9", "absent"):
            with self.subTest(dependency=dependency), self.assertRaises(ValueError):
                shared.resolve(dependency, table)

    def test_main_reports_and_exits(self):
        with tempfile.TemporaryDirectory() as directory:
            app = Path(directory, "app.lock")
            native = Path(directory, "native.lock")
            app.write_text(lock(), encoding="utf-8")
            native.write_text(lock(), encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(shared.main(["--app", str(app), "--native", str(native)]), 0)
            self.assertIn("resolve identically", out.getvalue())
            native.write_text(lock(sqlite="0.42.0"), encoding="utf-8")
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(shared.main(["--app", str(app), "--native", str(native)]), 1)
            self.assertIn("libsqlite3-sys: app 0.41.0, native 0.42.0", err.getvalue())


if __name__ == "__main__":
    unittest.main()
