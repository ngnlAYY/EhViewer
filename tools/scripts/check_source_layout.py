#!/usr/bin/env python3
"""Fail-closed source layout gate for the repository (std-only, read-only).

Rules mirror docs/architecture.md: explicit root entry allowlist, thin crate
roots, no #[path] module trees, no name.rs next to name/mod.rs, explicit
directory names, per-package README and workspace lints, production line
limits, and per-directory file-count limits with shrink-only baselines.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASELINE = Path(__file__).with_name("source-layout.baseline")
DIR_BASELINE = Path(__file__).with_name("dir-density.baseline")
ROOT_ALLOWLIST = frozenset(
    {
        ".cargo",
        ".editorconfig",
        ".github",
        ".gitignore",
        ".java-version",
        "Cargo.lock",
        "Cargo.toml",
        "LICENSE",
        "NOTICE",
        "README.md",
        "build.gradle.kts",
        "client",
        "docs",
        "gradle",
        "gradle.properties",
        "gradlew",
        "gradlew.bat",
        "rust",
        "rust-toolchain.toml",
        "rustfmt.toml",
        "settings.gradle.kts",
        "tools",
    }
)
PACKAGE_DIRECTORIES = ("rust/apps", "rust/crates")
DENSITY_ROOTS = ("rust/apps", "rust/crates", "client")
ROOT_FILES = {"lib.rs", "main.rs"}
GENERIC_NAMES = {"common", "helpers", "misc", "shared", "util", "utils"}
FILE_LIMIT = 600
MOD_LIMIT = 500
DIR_FILE_LIMIT = 16
SOURCE_EXTENSIONS = {".rs", ".kt", ".java"}
EXCLUDED_DIR_PARTS = frozenset({"target", "build", "tests", "benches", "test", "androidTest"})
INLINE_TESTS = re.compile(
    r"^#\[cfg\(test\)\]\n(?:(?:#\[.*\]|//.*)\n)*mod \w+ \{", re.MULTILINE
)
PATH_ATTRIBUTE = re.compile(r"#\s*\[\s*path\s*=")


def packages(root: Path) -> list[Path]:
    """Every workspace member directory; members are exactly rust/apps/* and rust/crates/*."""
    return sorted(
        path
        for directory in PACKAGE_DIRECTORIES
        if (root / directory).is_dir()
        for path in (root / directory).iterdir()
        if path.is_dir()
    )


def tracked_root_entries(root: Path) -> set[str] | None:
    """Return top-level tracked paths from git, or None outside a checkout."""
    if not (root / ".git").exists():
        return None
    output = subprocess.run(
        ["git", "-C", str(root), "ls-files", "-z"],
        capture_output=True,
        check=True,
    ).stdout
    entries = set()
    for raw in output.split(b"\0"):
        if not raw:
            continue
        entries.add(raw.decode("utf-8").split("/", 1)[0])
    return entries


def test_only(path: Path) -> bool:
    """Whether a parent declares the module under `#[cfg(test)]`."""
    name = path.parent.name if path.name == "mod.rs" else path.stem
    directory = path.parent.parent if path.name == "mod.rs" else path.parent
    declaration = re.compile(
        r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+" + re.escape(name) + r"\s*;"
    )
    parents = [directory / "mod.rs", directory / "lib.rs", directory / "main.rs"]
    parents.append(directory.with_suffix(".rs"))
    return any(
        parent.is_file() and declaration.search(parent.read_text(encoding="utf-8"))
        for parent in parents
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
    """Parse 'count  path' rows; comments and blank lines ignored."""
    result = {}
    for row in path.read_text(encoding="utf-8").splitlines():
        if not row.strip() or row.startswith("#"):
            continue
        count, name = row.split(maxsplit=1)
        result[name] = int(count)
    return result


def directory_source_counts(root: Path) -> dict[str, int]:
    """Count direct production source files per directory under rust/ and client/."""
    counts: dict[str, int] = {}
    for base in DENSITY_ROOTS:
        directory = root / base
        if not directory.is_dir():
            continue
        for path in sorted(directory.rglob("*")):
            if not path.is_file() or path.suffix not in SOURCE_EXTENSIONS:
                continue
            parts = path.relative_to(root).parts
            if any(part in EXCLUDED_DIR_PARTS for part in parts):
                continue
            if path.name == "tests.rs" or path.name.endswith(("Test.kt", "Tests.kt", "Test.java")):
                continue
            if path.suffix == ".rs" and test_only(path):
                continue
            if generated(path.read_text(encoding="utf-8")):
                continue
            parent = path.parent.relative_to(root).as_posix()
            counts[parent] = counts.get(parent, 0) + 1
    return counts


def _check_shrink_baseline(
    counts: dict[str, int],
    baseline: dict[str, int],
    limit: int,
    unit: str,
    problems: list[str],
) -> None:
    used = set()
    for name, count in sorted(counts.items()):
        if count <= limit:
            continue
        allowed = baseline.get(name)
        used.add(name)
        if allowed is None:
            problems.append(f"{name}: {count} {unit} exceed {limit}")
        elif count > allowed:
            problems.append(f"{name}: {count} {unit} exceed baseline {allowed}")
        elif count < allowed:
            problems.append(f"{name}: shrank to {count}; lower the baseline")
    for stale in sorted(set(baseline) - used):
        problems.append(f"{stale}: baseline entry no longer needed; remove it")


def check(
    root: Path = ROOT,
    baseline: dict[str, int] | None = None,
    dir_baseline: dict[str, int] | None = None,
    tracked_roots: set[str] | None = None,
) -> list[str]:
    """Return every violation; an empty list means the layout gate passed."""
    baseline = load_baseline(BASELINE) if baseline is None else baseline
    if dir_baseline is None:
        dir_baseline = load_baseline(DIR_BASELINE) if root == ROOT else {}
    problems = []
    roots = tracked_root_entries(root) if tracked_roots is None else tracked_roots
    if roots is not None:
        for unexpected in sorted(roots - ROOT_ALLOWLIST):
            problems.append(f"{unexpected}: unexpected tracked root entry")
    members = packages(root)
    if not members:
        problems.append("no workspace packages under rust/apps/ or rust/crates/")
    line_counts: dict[str, int] = {}
    used = set()
    for package in members:
        name = package.relative_to(root).as_posix()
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
                    f"{path.relative_to(root).as_posix()}: crate root holds only lib.rs/main.rs"
                )
        for path in sorted(package.rglob("*.rs")):
            relative = path.relative_to(root).as_posix()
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
            line_counts[relative] = lines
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
    _check_shrink_baseline(
        directory_source_counts(root),
        dir_baseline,
        DIR_FILE_LIMIT,
        "production source files",
        problems,
    )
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
    print("Source layout passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
