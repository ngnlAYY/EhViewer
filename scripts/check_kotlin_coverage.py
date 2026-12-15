#!/usr/bin/env python3
"""Require at least 95% line coverage of every production Kotlin and Java source file.

Reads the XML report of Kover (`./gradlew koverXmlReport`: the Robolectric unit tests
over the code of shared/ and android/); `--run` produces it first. Kover's report has a
record for every source file, so each file is checked on its own. Files in EXEMPT run
only on a device or only start the Rust library, which does not load on the host.
"""

import argparse
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPORT = ROOT / "build/reports/kover/report.xml"
MINIMUM = 95
SOURCE_DIRECTORIES = (
    "shared/src/commonMain/kotlin",
    "shared/src/androidMain/kotlin",
    "android/src/main/kotlin",
    "android/src/main/java",
)
EXEMPT = {
    "moe/tarsin/ehviewer/rust/MainActivity.kt": "the activity's Android calls and the Rust intent hand-over, device only",
    "moe/tarsin/ehviewer/rust/ui/EhApp.kt": "starts the Rust shell through the UniFFI library, which loads on a device only",
}
JAVA_REASON = "Java classes whose natives Rust registers, device only"


def sources(root: Path = ROOT) -> list[str]:
    """Production source files as package paths, such as moe/tarsin/Name.kt."""
    found = []
    for directory in SOURCE_DIRECTORIES:
        base = root / directory
        for path in sorted(base.rglob("*")):
            if path.suffix in (".kt", ".java"):
                found.append(path.relative_to(base).as_posix())
    return sorted(found)


def exempt(source: str) -> bool:
    """Whether a source is platform glue the host tests cannot run."""
    return source in EXEMPT or source.endswith(".java")


def lines(report: ET.Element) -> dict[str, tuple[int, int]]:
    """The (missed, covered) lines of each source file of the report, by package path."""
    found = {}
    for package in report.iter("package"):
        for source in package.findall("sourcefile"):
            counter = next(
                (c for c in source.findall("counter") if c.get("type") == "LINE"), None
            )
            if counter is None:
                continue
            key = package.get("name", "") + "/" + source.get("name", "")
            found[key] = (int(counter.get("missed", "0")), int(counter.get("covered", "0")))
    return found


def check(source: str, measured: dict[str, tuple[int, int]]) -> float:
    """The line coverage of one source file, at least MINIMUM percent."""
    if source not in measured:
        raise ValueError(f"{source}: no coverage record")
    missed, covered = measured[source]
    if missed + covered == 0:
        raise ValueError(f"{source}: empty line coverage")
    percentage = covered * 100 / (missed + covered)
    if percentage < MINIMUM:
        raise ValueError(f"{source}: lines {percentage:.2f}% < {MINIMUM}%")
    return percentage


def main(arguments: list[str] | None = None, root: Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, nargs="?", default=REPORT)
    parser.add_argument("--run", action="store_true", help="produce the report first")
    args = parser.parse_args(arguments)
    if args.run:
        subprocess.run(
            [str(root / "gradlew"), "--no-daemon", "--max-workers=2", "koverXmlReport"],
            cwd=root,
            check=True,
        )
    try:
        measured = lines(ET.parse(args.report).getroot())
    except (OSError, ET.ParseError) as error:
        print(f"Coverage report unreadable: {error}", file=sys.stderr)
        return 1
    present = set(sources(root))
    failures = 0
    for stale in sorted(set(EXEMPT) - present):
        print(f"FAIL {stale}: exempt file does not exist")
        failures += 1
    checked = [source for source in sorted(present) if not exempt(source)]
    for source in checked:
        try:
            percentage = check(source, measured)
        except ValueError as error:
            print(f"FAIL {error}")
            failures += 1
        else:
            print(f"{source}: lines {percentage:.2f}%")
    print(f"{len(checked) - failures}/{len(checked)} files at {MINIMUM}% or more")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
