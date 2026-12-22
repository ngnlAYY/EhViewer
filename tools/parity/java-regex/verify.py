"""Runs the corpus through the host JDK and compares with expected.tsv.

Usage: python3 -B tools/parity/java-regex/verify.py [--write]

Without --write the outcomes of this JDK must equal expected.tsv byte for
byte; --write replaces expected.tsv after review.
"""

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

LANE = Path(__file__).resolve().parent
sys.path.insert(0, str(LANE))

from corpus import CASES, ICU_DIFFERENCES  # noqa: E402
from icu import Icu  # noqa: E402

EXPECTED = LANE / "expected.tsv"


def escape(text):
    """Escapes a string into one tab-free, newline-free field."""
    out = []
    for char in text:
        code = ord(char)
        if char == "\\":
            out.append("\\\\")
        elif char == "\t":
            out.append("\\t")
        elif char == "\n":
            out.append("\\n")
        elif 0x20 <= code < 0x7F:
            out.append(char)
        else:
            out.append("\\u{%X}" % code)
    return "".join(out)


def case_lines(cases=CASES):
    """The input lines of the oracle: escaped pattern, tab, escaped input."""
    lines = []
    for pattern, inputs in cases:
        for text in inputs:
            lines.append(escape(pattern) + "\t" + escape(text))
    return lines


def java_tool(name):
    home = os.environ.get("JAVA_HOME")
    return str(Path(home) / "bin" / name) if home else name


def run_oracle(lines):
    """Compiles and runs Oracle.java, returning the output lines."""
    with tempfile.TemporaryDirectory() as scratch:
        scratch = Path(scratch)
        cases = scratch / "cases.tsv"
        cases.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        subprocess.run(
            [java_tool("javac"), "-encoding", "UTF-8", "-d", str(scratch), str(LANE / "Oracle.java")],
            check=True,
        )
        result = subprocess.run(
            [java_tool("java"), "-cp", str(scratch), "Oracle", str(cases)],
            check=True,
            capture_output=True,
        )
    return result.stdout.decode("utf-8").splitlines()


def check_icu(produced):
    """The corpus agrees with the pinned ICU; the listed differences still differ."""
    icu = Icu()
    cases = [(p, t) for p, inputs in CASES for t in inputs]
    for (pattern, text), line in zip(cases, produced):
        if icu.outcome(pattern, text) != line.split("\t")[2]:
            sys.exit("ICU %s disagrees with the JDK on %r %r" % (icu.version, pattern, text))
    differences = run_oracle(case_lines(ICU_DIFFERENCES))
    pairs = [(p, t) for p, inputs in ICU_DIFFERENCES for t in inputs]
    for (pattern, text), line in zip(pairs, differences):
        if icu.outcome(pattern, text) == line.split("\t")[2]:
            sys.exit("ICU %s no longer differs from the JDK on %r %r" % (icu.version, pattern, text))
    return icu.version


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="replace expected.tsv")
    args = parser.parse_args()
    lines = case_lines()
    if len(set(lines)) != len(lines):
        sys.exit("the corpus repeats a case")
    produced = run_oracle(lines)
    if len(produced) != len(lines):
        sys.exit("the oracle answered %d of %d cases" % (len(produced), len(lines)))
    text = "\n".join(produced) + "\n"
    icu_version = check_icu(produced)
    if args.write:
        EXPECTED.write_text(text, encoding="utf-8", newline="\n")
        print("wrote %d cases" % len(produced))
        return
    if not EXPECTED.exists() or EXPECTED.read_text(encoding="utf-8") != text:
        sys.exit("expected.tsv differs from this JDK; review and rerun with --write")
    print("java-regex: %d cases match the JDK and ICU %s" % (len(produced), icu_version))


if __name__ == "__main__":
    main()
