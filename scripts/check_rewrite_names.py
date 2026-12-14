#!/usr/bin/env python3
"""Validate names and module paths owned by the Rust-first rewrite.

Rustc and Clippy enforce identifier casing inside Rust code. This gate adds the
repository rules they cannot see: crate/package alignment, source-path naming and
forbidden catch-all modules. Every package under crates/ and apps/ is covered.
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path


FORBIDDEN_MODULES = frozenset({"common", "helpers", "manager", "misc", "utils"})
SNAKE_CASE = re.compile(r"^[a-z][a-z0-9]*(?:_[a-z0-9]+)*$")
CORE_CRATE = re.compile(r"^eh_([a-z][a-z0-9]*(?:_[a-z0-9]+)*)$")
APPLICATION_CRATE = re.compile(r"^ehviewer(?:-([a-z][a-z0-9]*(?:-[a-z0-9]+)*))?$")
RUST_MODULE = re.compile(
    r"^\s*(?:#\[[^\n]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?"
    r"mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*[;{]",
    re.MULTILINE,
)
RUST_RAW_STRING = re.compile(r"(?:br|r)(?P<hashes>#{0,255})\"")


def _relative(path: Path, root: Path) -> str:
    """Return a stable repository-relative path for diagnostics."""

    return path.relative_to(root).as_posix()


def _check_domain_name(name: str, label: str, errors: list[str]) -> None:
    if not SNAKE_CASE.fullmatch(name):
        errors.append(f"{label}: expected snake_case domain name, found {name!r}")
    if name in FORBIDDEN_MODULES:
        errors.append(f"{label}: forbidden catch-all module name {name!r}")


def _mask_non_code(text: str) -> str:
    """Replace comments and string contents with spaces while preserving lines."""

    masked = list(text)
    index = 0
    while index < len(text):
        if text.startswith("//", index):
            end = text.find("\n", index + 2)
            end = len(text) if end < 0 else end
            for position in range(index, end):
                masked[position] = " "
            index = end
            continue

        if text.startswith("/*", index):
            depth = 1
            end = index + 2
            while end < len(text) and depth:
                if text.startswith("/*", end):
                    depth += 1
                    end += 2
                elif text.startswith("*/", end):
                    depth -= 1
                    end += 2
                else:
                    end += 1
            for position in range(index, end):
                if masked[position] != "\n":
                    masked[position] = " "
            index = end
            continue

        raw = RUST_RAW_STRING.match(text, index)
        if raw is not None:
            terminator = '"' + raw.group("hashes")
            end = text.find(terminator, raw.end())
            end = len(text) if end < 0 else end + len(terminator)
            for position in range(index, end):
                if masked[position] != "\n":
                    masked[position] = " "
            index = end
            continue

        if text[index] == '"':
            end = index + 1
            while end < len(text):
                if text[end] == "\\":
                    end = min(end + 2, len(text))
                elif text[end] == '"':
                    end += 1
                    break
                else:
                    end += 1
            for position in range(index, end):
                if masked[position] != "\n":
                    masked[position] = " "
            index = end
            continue

        index += 1
    return "".join(masked)


def _check_package_directory(directory: Path, root: Path, errors: list[str]) -> str | None:
    """Return the domain part of a package directory name, or report why not."""

    label = _relative(directory, root)
    core = CORE_CRATE.fullmatch(directory.name)
    application = APPLICATION_CRATE.fullmatch(directory.name)
    if core is None and application is None:
        errors.append(
            f"{label}: package directory must be eh_<snake_case> or "
            "ehviewer[-<kebab-case>]"
        )
        return None
    domain = (core or application).group(1)
    if domain is not None:
        _check_domain_name(domain.replace("-", "_"), label, errors)
    return domain


def _check_package(package_directory: Path, root: Path, errors: list[str]) -> None:
    _check_package_directory(package_directory, root, errors)
    manifest = package_directory / "Cargo.toml"
    if not manifest.is_file():
        errors.append(f"{_relative(package_directory, root)}: Cargo.toml is missing")
        return
    try:
        with manifest.open("rb") as stream:
            package = tomllib.load(stream).get("package")
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        errors.append(f"{_relative(manifest, root)}: cannot read package metadata: {error}")
        return
    if not isinstance(package, dict):
        errors.append(f"{_relative(manifest, root)}: package metadata must be a TOML table")
        return
    if package.get("name") != package_directory.name:
        errors.append(
            f"{_relative(manifest, root)}: package name must be "
            f"{package_directory.name!r}, found {package.get('name')!r}"
        )

    source_root = package_directory / "src"
    if not source_root.is_dir():
        errors.append(f"{_relative(package_directory, root)}: src directory is missing")
        return
    for source in sorted(source_root.rglob("*.rs")):
        relative_source = source.relative_to(source_root)
        for directory in relative_source.parts[:-1]:
            _check_domain_name(directory, _relative(source.parent, root), errors)
        if source.stem not in {"lib", "mod", "main"}:
            _check_domain_name(source.stem, _relative(source, root), errors)

        text = _mask_non_code(source.read_text(encoding="utf-8"))
        for module in RUST_MODULE.findall(text):
            _check_domain_name(module, _relative(source, root), errors)


def check_repository(root: Path) -> list[str]:
    """Return every rewrite naming violation below ``root``."""

    errors: list[str] = []
    for group in ("crates", "apps"):
        packages = root / group
        if not packages.is_dir():
            errors.append(f"{group}: package directory is missing")
            continue
        for package in sorted(path for path in packages.iterdir() if path.is_dir()):
            _check_package(package, root, errors)
    return errors


def main() -> int:
    """Run the naming gate against the repository containing this script."""

    root = Path(__file__).resolve().parents[1]
    errors = check_repository(root)
    if errors:
        print("Rust rewrite naming check failed:", file=sys.stderr)
        for error in errors:
            print(f"- {error}", file=sys.stderr)
        return 1
    print("Rust rewrite naming check passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
