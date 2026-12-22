"""The pinned-input reader refuses what is not the pinned file."""

import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import inputs  # noqa: E402


class InputsTest(unittest.TestCase):
    def test_only_the_pinned_file_is_read(self):
        with tempfile.TemporaryDirectory() as scratch:
            scratch = Path(scratch)
            manifest = scratch / "inputs.json"
            item = {
                "name": "demo",
                "version": "1",
                "sha256": hashlib.sha256(b"pinned").hexdigest(),
                "url": "https://example.invalid/demo.jar",
                "cache": "demo/demo.jar",
            }
            manifest.write_text(json.dumps({"files": [item]}), encoding="utf-8")
            with mock.patch.object(inputs, "MANIFEST", manifest), mock.patch.dict(
                os.environ, {"GRADLE_USER_HOME": str(scratch)}
            ):
                target = inputs.path(item)
                with self.assertRaisesRegex(inputs.InputError, "parity fetch"):
                    inputs.verified("demo")
                target.parent.mkdir(parents=True)
                target.write_bytes(b"other")
                with self.assertRaisesRegex(inputs.InputError, "not the pinned"):
                    inputs.verified("demo")
                target.write_bytes(b"pinned")
                self.assertEqual(inputs.verified("demo"), target)
                with self.assertRaisesRegex(inputs.InputError, "no input"):
                    inputs.verified("absent")


if __name__ == "__main__":
    unittest.main()
