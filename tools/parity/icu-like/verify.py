#!/usr/bin/env python3
"""ICU LIKE lane: prove the storage port against ICU 76 and SQLite's own C code.

1. The generated simple-folding table is current for the pinned CaseFolding.txt.
2. The table equals ICU's u_foldCase(c, U_FOLD_CASE_DEFAULT) for every code point
   and for out-of-range values (the pinned ICU 76 = Unicode 16.0, loaded with
   ctypes).
3. icuLikeCompare and its UTF-8 macros, extracted verbatim from the pinned bundled
   SQLite 3.55.0 amalgamation and linked against ICU 76, produce the committed
   differential cases; the Rust unit test replays them through the port.

Offline only: nothing here touches application data or the network.
"""

import argparse
import ctypes
import hashlib
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import export_folding

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import inputs  # noqa: E402

NATIVE = Path(__file__).resolve().parents[3]
CASES = NATIVE / "rust/crates/ehviewer-storage/src/icu_like/cases.txt"
AMALGAMATION_SHA256 = "d16663a4682aed21b2e595c68d94758b94c1efba655636093cf18f12b4c1df5a"
CARGO_HOME = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
DEFAULT_AMALGAMATION = CARGO_HOME / (
    "registry/src/index.crates.io-1949cf8c6b5b557f/"
    "libsqlite3-sys-0.41.0/sqlite3/sqlite3.c"
)
DEFAULT_FOLDING = Path(__file__).resolve().parent / "CaseFolding-16.0.0.txt"
FOLD_SYMBOL = "u_foldCase_76"
SEED = 20261212
RANDOM_CASES = 1500
START = "static const unsigned char icuUtf8Trans1[] = {"
END = "/*\n** Implementation of the like() SQL function."
TOKENS = [
    b"%",
    b"_",
    b"!",
    b"a",
    b"A",
    b"k",
    b"s",
    b"S",
    b"\xc3\xa4",
    b"\xc3\x84",
    b"\xc3\x9f",
    b"\xe1\xba\x9e",
    b"\xce\xa3",
    b"\xcf\x82",
    b"\xcf\x83",
    b"\xe2\x84\xaa",
    b"\xc5\xbf",
    b"\xe6\x97\xa5",
    b"\x80",
    b"\xff",
    b"\xc0\x80",
    b"\xed\xa0\x80",
    b"\xef\xbf\xbe",
    b"\xf7\xbf\xbf\xbf",
    b"\x00",
    b"\xc3",
]
ESCAPES = [0, ord("!"), ord("_"), ord("%"), 0xE4]
VARIANTS = {
    b"a": [b"A"],
    b"A": [b"a"],
    b"k": [b"K", b"\xe2\x84\xaa"],
    b"s": [b"S", b"\xc5\xbf"],
    b"S": [b"s", b"\xc5\xbf"],
    b"\xc3\xa4": [b"\xc3\x84"],
    b"\xc3\x84": [b"\xc3\xa4"],
    b"\xc3\x9f": [b"\xe1\xba\x9e"],
    b"\xe1\xba\x9e": [b"\xc3\x9f"],
    b"\xce\xa3": [b"\xcf\x82", b"\xcf\x83"],
    b"\xcf\x82": [b"\xce\xa3"],
    b"\xcf\x83": [b"\xce\xa3"],
    b"\xe2\x84\xaa": [b"k"],
    b"\xc5\xbf": [b"s"],
}
HANDPICKED = [
    (b"abc%_", b"abc", 0),
    (b"%_x", b"ax", ord("_")),
    (b"5", b"5", ord("5")),
    (b"55", b"5", ord("5")),
    (b"%a%a%b", b"aaaaab", 0),
    (b"\xc0\x80", b"\xef\xbf\xbd", 0),
    (b"_", b"\xff\x80", 0),
    (b"a", b"a\x00b", 0),
    (b"", b"", 0),
    (b"%", b"", 0),
]

HARNESS = """#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef int32_t UChar32;
#define U_FOLD_CASE_DEFAULT 0
int32_t u_foldCase_76(int32_t c, uint32_t options);
#define u_foldCase u_foldCase_76
%s
static unsigned char hex_buffer[2][8192];
static void decode(const char *hex, unsigned char *out) {
  size_t n = strlen(hex) / 2;
  for (size_t i = 0; i < n; i++) {
    unsigned int byte;
    sscanf(hex + 2 * i, "%%2x", &byte);
    out[i] = (unsigned char)byte;
  }
  out[n] = 0;
}
int main(void) {
  char pattern[8192], string[8192];
  unsigned int escape;
  while (scanf("%%8191s %%8191s %%x", pattern, string, &escape) == 3) {
    decode(strcmp(pattern, ".") ? pattern : "", hex_buffer[0]);
    decode(strcmp(string, ".") ? string : "", hex_buffer[1]);
    printf("%%d\\n", icuLikeCompare(hex_buffer[0], hex_buffer[1], (UChar32)escape));
  }
  return 0;
}
"""


def fail(message: str) -> None:
    """Fail closed with one redacted line."""
    raise SystemExit(f"ICU LIKE lane failed: {message}")


def extract(amalgamation: Path) -> str:
    """icuUtf8Trans1 through icuLikeCompare, verbatim from the pinned file."""
    data = amalgamation.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != AMALGAMATION_SHA256:
        fail(f"amalgamation SHA-256 {digest} is not the pinned {AMALGAMATION_SHA256}")
    text = data.decode("utf-8")
    start = text.index(START)
    end = text.index(END, start)
    return text[start:end]


def table() -> dict[int, int]:
    """Parse the committed Rust folding table."""
    source = export_folding.OUTPUT.read_text(encoding="utf-8")
    return {
        int(a, 16): int(b, 16)
        for a, b in re.findall(r"\(0x([0-9A-F]+), 0x([0-9A-F]+)\)", source)
    }


def check_icu_folding(libraries: dict[str, Path]) -> int:
    """Every code point and out-of-range value folds like ICU 76."""
    ctypes.CDLL(str(libraries["icudata"]), mode=ctypes.RTLD_GLOBAL)
    library = ctypes.CDLL(str(libraries["icuuc"]))
    fold = getattr(library, FOLD_SYMBOL)
    fold.restype = ctypes.c_int32
    fold.argtypes = [ctypes.c_int32, ctypes.c_uint32]
    mapping = table()
    values = [*range(0x110000), 0x110000, 0x1FFFFF, 0x7FFFFFFF, -1, -0x80000000]
    for value in values:
        expected = fold(value, 0)
        actual = mapping.get(value, value)
        if expected != actual:
            fail(f"fold mismatch at {value:#x}: ICU {expected:#x}, table {actual:#x}")
    return len(values)


def instantiate(generator: random.Random, pattern: list[bytes]) -> list[bytes]:
    """A string the pattern probably matches: wildcards filled, letters re-cased."""
    filler = [token for token in TOKENS if token != b"\x00"]
    string = []
    for token in pattern:
        if token == b"%":
            string.extend(
                generator.choice(filler) for _ in range(generator.randint(0, 3))
            )
        elif token == b"_":
            string.append(generator.choice(filler))
        else:
            string.append(generator.choice([token, *VARIANTS.get(token, [])]))
    if generator.random() < 0.3 and string:
        del string[generator.randrange(len(string))]
    return string


def cases() -> list[tuple[bytes, bytes, int]]:
    """Handpicked quirks, random token pairs and pattern-derived strings."""
    generator = random.Random(SEED)
    result = list(HANDPICKED)
    for index in range(RANDOM_CASES):
        pattern = [generator.choice(TOKENS) for _ in range(generator.randint(0, 7))]
        if index % 2:
            string = instantiate(generator, pattern)
        else:
            string = [generator.choice(TOKENS) for _ in range(generator.randint(0, 9))]
        result.append((b"".join(pattern), b"".join(string), generator.choice(ESCAPES)))
    return result


def run_harness(
    amalgamation: Path,
    libraries: dict[str, Path],
    loads: list[tuple[bytes, bytes, int]],
) -> str:
    """Compile the extracted C code against ICU 76 and render the fixture."""
    with tempfile.TemporaryDirectory(prefix="ehviewer-icu-like-") as scratch:
        source = Path(scratch) / "harness.c"
        binary = Path(scratch) / "harness"
        source.write_text(HARNESS % extract(amalgamation), encoding="utf-8")
        linked = [str(libraries["icuuc"]), str(libraries["icudata"])]
        subprocess.run(
            ["cc", "-O1", "-std=c11", "-o", str(binary), str(source), *linked],
            check=True,
        )
        stdin = "".join(
            f"{pattern.hex() or '.'} {string.hex() or '.'} {escape:x}\n"
            for pattern, string, escape in loads
        )
        output = subprocess.run(
            [str(binary)],
            input=stdin,
            capture_output=True,
            text=True,
            check=True,
            env={**os.environ, "LD_LIBRARY_PATH": str(libraries["icuuc"].parent)},
        ).stdout.split()
    if len(output) != len(loads) or set(output) - {"0", "1"}:
        fail("harness output does not match its inputs")
    lines = [
        "# Generated by tools/parity/icu-like/verify.py from SQLite 3.55.0 icuLikeCompare",
        "# linked against ICU 76 (u_foldCase_76). pattern\tstring\tescape\tresult (hex bytes).",
    ]
    lines.extend(
        f"{pattern.hex()}\t{string.hex()}\t{escape:x}\t{result}"
        for (pattern, string, escape), result in zip(loads, output, strict=True)
    )
    return "\n".join(lines) + "\n"


def main() -> int:
    """Check (default) or regenerate (--write) the lane outputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--amalgamation", type=Path, default=DEFAULT_AMALGAMATION)
    parser.add_argument("--folding-source", type=Path, default=DEFAULT_FOLDING)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected_table = export_folding.render(
        export_folding.mappings(export_folding.load(args.folding_source))
    )
    if export_folding.OUTPUT.read_text(encoding="utf-8") != expected_table:
        fail("generated folding table is stale")
    loads = cases()
    with tempfile.TemporaryDirectory(prefix="ehviewer-icu-") as scratch:
        try:
            _, libraries = inputs.icu_libraries(Path(scratch))
        except inputs.InputError as error:
            fail(str(error))
        checked = check_icu_folding(libraries)
        fixture = run_harness(args.amalgamation, libraries, loads)
    if args.write:
        CASES.write_text(fixture, encoding="utf-8")
    elif CASES.read_text(encoding="utf-8") != fixture:
        fail("committed differential cases differ from the C harness")
    matches = sum(line.endswith("\t1") for line in fixture.splitlines())
    print(f"Folding table equals ICU 76 u_foldCase for {checked} values")
    print(f"C icuLikeCompare differential: {len(loads)} cases, {matches} matches")
    return 0


if __name__ == "__main__":
    sys.exit(main())
