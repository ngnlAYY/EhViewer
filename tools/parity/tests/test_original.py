"""Regressions for reading the original application from its commit."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("original", WORKSPACE / "tools/original.py")
if spec is None or spec.loader is None:
    raise RuntimeError("Cannot load the original-commit reader")
original = importlib.util.module_from_spec(spec)
spec.loader.exec_module(original)


class OriginalTest(unittest.TestCase):
    def test_reads_a_file_of_the_original_application(self):
        manifest = original.read_bytes("app/src/main/AndroidManifest.xml")
        self.assertIn(b"<manifest", manifest)

    def test_lists_files_under_a_prefix(self):
        names = original.list_files("core/data/schemas/com.ehviewer.core.database.SearchDatabase")
        self.assertEqual([Path(name).name for name in names], ["1.json", "2.json"])

    def test_extracts_files_at_their_repository_paths(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = original.extract(["app/src/main/res/values/dimens.xml"], Path(temporary))
            extracted = root / "app/src/main/res/values/dimens.xml"
            self.assertEqual(
                extracted.read_bytes(), original.read_bytes("app/src/main/res/values/dimens.xml")
            )

    def test_a_missing_path_is_an_error(self):
        with self.assertRaises(original.OriginalError):
            original.read_bytes("app/does-not-exist")
        with tempfile.TemporaryDirectory() as temporary, self.assertRaises(original.OriginalError):
            original.extract(["app/does-not-exist"], Path(temporary))
        with tempfile.TemporaryDirectory() as temporary, self.assertRaises(original.OriginalError):
            original.extract([], Path(temporary))


if __name__ == "__main__":
    unittest.main()
