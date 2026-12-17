#!/usr/bin/env python3
"""Tests for the oracle output checks; synthetic inputs only."""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import evidence  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[3]


def record(raw, text):
    """One oracle record for raw bytes that decode to text."""
    utf16 = text.encode("utf-16-be")
    canonical = text.encode("utf-8")
    return bytes([len(raw)]) + raw + bytes([len(utf16) // 2]) + utf16 + len(canonical).to_bytes(2, "big") + canonical


def golden(*records):
    """A complete oracle file."""
    return b"JU01" + b"".join(records) + b"\xff" + len(records).to_bytes(4, "big")


class GoldenShape(unittest.TestCase):
    """parse_golden accepts the layout and rejects every malformed variant."""

    def test_accepts_consistent_records(self):
        data = golden(record(b"", ""), record(b"a", "a"), record("é".encode(), "é"))
        self.assertEqual(evidence.parse_golden(data, 3), 3)

    def test_rejects_bad_magic(self):
        with self.assertRaises(ValueError):
            evidence.parse_golden(b"XX01" + golden()[4:], 0)

    def test_rejects_count_mismatch(self):
        with self.assertRaises(ValueError):
            evidence.parse_golden(golden(record(b"a", "a")), 2)

    def test_rejects_truncation(self):
        with self.assertRaises(ValueError):
            evidence.parse_golden(golden(record(b"a", "a"))[:-2], 1)

    def test_rejects_trailing_bytes(self):
        with self.assertRaises(ValueError):
            evidence.parse_golden(golden(record(b"a", "a")) + b"x", 1)

    def test_rejects_disagreeing_utf16_and_utf8(self):
        bad = bytes([1]) + b"a" + bytes([1]) + "a".encode("utf-16-be") + (1).to_bytes(2, "big") + b"b"
        with self.assertRaises(ValueError):
            evidence.parse_golden(golden(bad), 1)

    def test_rejects_oversized_input(self):
        with self.assertRaises(ValueError):
            evidence.parse_golden(golden(bytes([65]) + bytes(65)), 1)


class Files(unittest.TestCase):
    """Hash binding and descriptor checks."""

    def test_replay_rejects_wrong_digest(self):
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "oracle.bin"
            path.write_bytes(b"\0" * evidence.GOLDEN_SIZE)
            with self.assertRaises(ValueError):
                evidence.replay(path)

    def test_bind_rejects_drifted_file(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = pathlib.Path(directory) / "pins.json"
            target = pathlib.Path(directory) / "file"
            target.write_bytes(b"x")
            manifest.write_text(json.dumps({"files": {str(target): "0" * 64}}))
            with self.assertRaises(ValueError):
                evidence.bind(ROOT, manifest)

    def test_bind_rejects_duplicate_keys(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = pathlib.Path(directory) / "pins.json"
            manifest.write_text('{"files": {}, "files": {}}')
            with self.assertRaises(ValueError):
                evidence.bind(ROOT, manifest)

    def test_descriptor_matches_pinned_output(self):
        evidence.frozen(ROOT / "tools/parity/jvm-utf8/frozen-jvm.json")


if __name__ == "__main__":
    unittest.main()
