#!/usr/bin/env python3
"""Fail-closed source layout gate for the native workspace (std-only, read-only).

Rules mirror docs/architecture.md: thin crate roots, no #[path] module trees,
no name.rs next to name/mod.rs, explicit directory names, per-package README
and workspace lints, and production line limits with a shrink-only baseline.
"""

import re
import sys
from pathlib import Path

NATIVE = Path(__file__).resolve().parents[2]
BASELINE = Path(__file__).with_name("source-layout.baseline")
PACKAGE_DIRECTORIES = ("apps", "crates")
ROOT_FILES = {"lib.rs", "main.rs"}
GENERIC_NAMES = {"common", "helpers", "misc", "shared", "util", "utils"}
FILE_LIMIT = 600
MOD_LIMIT = 500
INLINE_TESTS = re.compile(
    r"^#\[cfg\(test\)\]\n(?:(?:#\[.*\]|//.*)\n)*mod \w+ \{", re.MULTILINE
)
PATH_ATTRIBUTE = re.compile(r"#\s*\[\s*path\s*=")


def packages(native: Path) -> list[Path]:
    """Every workspace member directory; members are exactly apps/* and crates/*."""
    return sorted(
        path
        for directory in PACKAGE_DIRECTORIES
        if (native / directory).is_dir()
        for path in (native / directory).iterdir()
        if path.is_dir()
    )


def production_lines(text: str) -> int:
    """Count lines before the first inline test module (external tests.rs never cut)."""
    match = INLINE_TESTS.search(text)
    production = text if match is None else text[: match.start()]
    return production.count("\n") + (
        1 if production and not production.endswith("\n") else 0
    )


def generated(text: str) -> bool:
    """Generated data is checked by its exporter, not by hand-written limits."""
    first = text.split("\n", 1)[0]
    return first.startswith(("//! Generated", "// Generated"))


def load_baseline(path: Path) -> dict[str, int]:
    """Parse 'lines  path' rows; comments and blank lines ignored."""
    result = {}
    for row in path.read_text(encoding="utf-8").splitlines():
        if not row.strip() or row.startswith("#"):
            continue
        count, name = row.split(maxsplit=1)
        result[name] = int(count)
    return result


def check(native: Path = NATIVE, baseline: dict[str, int] | None = None) -> list[str]:
    """Return every violation; an empty list means the layout gate passed."""
    baseline = load_baseline(BASELINE) if baseline is None else baseline
    problems = []
    used = set()
    members = packages(native)
    if not members:
        problems.append("no workspace packages under apps/ or crates/")
    for package in members:
        name = package.relative_to(native).as_posix()
        manifest = package / "Cargo.toml"
        if not manifest.is_file():
            problems.append(f"{name}: missing Cargo.toml")
        elif not re.search(
            r"^\[lints\]\nworkspace = true$",
            manifest.read_text(encoding="utf-8"),
            re.MULTILINE,
        ):
            problems.append(f"{name}: Cargo.toml must inherit [lints] workspace = true")
        if not (package / "README.md").is_file():
            problems.append(f"{name}: missing README.md")
        source = package / "src"
        for path in sorted(source.glob("*.rs")):
            if path.name not in ROOT_FILES:
                problems.append(
                    f"{path.relative_to(native).as_posix()}: crate root holds only lib.rs/main.rs"
                )
        for path in sorted(package.rglob("*.rs")):
            relative = path.relative_to(native).as_posix()
            text = path.read_text(encoding="utf-8")
            if PATH_ATTRIBUTE.search(text):
                problems.append(f"{relative}: #[path] module trees are not allowed")
            if path.name == "mod.rs" and path.parent.with_suffix(".rs").exists():
                problems.append(
                    f"{relative}: both {path.parent.name}.rs and {path.parent.name}/mod.rs exist"
                )
            for part in path.relative_to(package).parts[:-1]:
                if part in GENERIC_NAMES:
                    problems.append(f"{relative}: generic directory name '{part}'")
            if (
                "tests" in path.relative_to(package).parts[:1]
                or path.name == "tests.rs"
                or generated(text)
            ):
                continue
            lines = production_lines(text)
            limit = MOD_LIMIT if path.name == "mod.rs" else FILE_LIMIT
            if lines <= limit:
                continue
            allowed = baseline.get(relative)
            used.add(relative)
            if allowed is None:
                problems.append(f"{relative}: {lines} production lines exceed {limit}")
            elif lines > allowed:
                problems.append(
                    f"{relative}: {lines} production lines exceed baseline {allowed}"
                )
            elif lines < allowed:
                problems.append(f"{relative}: shrank to {lines}; lower the baseline")
    for stale in sorted(set(baseline) - used):
        problems.append(f"{stale}: baseline entry no longer needed; remove it")
    return problems


def main() -> int:
    """Print violations; nonzero exit when any rule fails."""
    try:
        problems = check()
    except (OSError, ValueError, UnicodeError) as error:
        print(f"Native source layout check failed: {error}", file=sys.stderr)
        return 1
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        return 1
    print("Native source layout passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
