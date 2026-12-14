"""Tests of the java-regex corpus encoding."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "java-regex"))

import corpus  # noqa: E402
import verify  # noqa: E402


class CorpusTest(unittest.TestCase):
    def test_escape_keeps_one_field_per_line(self):
        field = verify.escape("a\tb\n\\é\U0001F600")
        self.assertEqual(field, "a\\tb\\n\\\\\\u{E9}\\u{1F600}")
        self.assertNotIn("\t", field)
        self.assertNotIn("\n", field)

    def test_cases_are_unique_and_outside_the_icu_differences(self):
        lines = verify.case_lines()
        self.assertEqual(len(lines), len(set(lines)))
        known = {(p, t) for p, inputs in corpus.ICU_DIFFERENCES for t in inputs}
        cases = {(p, t) for p, inputs in corpus.CASES for t in inputs}
        self.assertFalse(known & cases)


if __name__ == "__main__":
    unittest.main()
