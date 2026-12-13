#!/usr/bin/env python3
"""Check that crates the app reuses from native/ resolve identically in both locks.

ADR 0010: the application workspace (app/src/main/rust) depends on native/ crates
by path and keeps its own Cargo.lock, the one that ships. Every crate name in
the dependency closure of the shared roots that both locks contain must resolve to
the same versions, sources and checksums, so native/ tests and gates run on what
ships. A name in only one closure is allowed: Cargo locks optional dependencies by
workspace membership and enabled features, which differ between the workspaces.
"""

import argparse
import sys
import tomllib
from pathlib import Path

ROOTS = ("ehviewer-storage", "ehviewer-database", "ehviewer-preferences", "ehviewer-signin")
APP_LOCK = "app/src/main/rust/Cargo.lock"
NATIVE_LOCK = "native/Cargo.lock"


def packages(lock):
    """Map (name, version) to each [[package]] entry of a parsed Cargo.lock."""
    table = {}
    for package in lock.get("package", []):
        table[(package["name"], package["version"])] = package
    return table


def resolve(dependency, table):
    """Resolve a lock dependency string: "name", "name version" or "name version (source)"."""
    parts = dependency.split(" ")
    if len(parts) > 1:
        key = (parts[0], parts[1])
        if key not in table:
            raise ValueError(f"unresolved dependency {dependency}")
        return key
    matches = [key for key in table if key[0] == parts[0]]
    if len(matches) != 1:
        raise ValueError(f"ambiguous or missing dependency {dependency}")
    return matches[0]


def closure(lock, roots):
    """name -> {version: (source, checksum)} for the roots and everything they depend on."""
    table = packages(lock)
    pending = []
    for root in roots:
        pending.append(resolve(root, table))
    seen = {}
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        package = table[key]
        seen[key] = (package.get("source"), package.get("checksum"))
        pending.extend(resolve(dependency, table) for dependency in package.get("dependencies", []))
    names = {}
    for (name, version), identity in seen.items():
        names.setdefault(name, {})[version] = identity
    return names


def differences(app, native, roots=ROOTS):
    """Human-readable differences between the shared closures of two parsed locks."""
    shipped = closure(app, roots)
    tested = closure(native, roots)
    lines = []
    for name in sorted(shipped.keys() & tested.keys()):
        if shipped[name].keys() != tested[name].keys():
            app_versions = ", ".join(sorted(shipped[name]))
            native_versions = ", ".join(sorted(tested[name]))
            lines.append(f"{name}: app {app_versions}, native {native_versions}")
        elif shipped[name] != tested[name]:
            lines.append(f"{name}: source or checksum differs")
    return lines


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--app", type=Path, default=Path(APP_LOCK))
    parser.add_argument("--native", type=Path, default=Path(NATIVE_LOCK))
    args = parser.parse_args(argv)
    found = differences(
        tomllib.loads(args.app.read_text(encoding="utf-8")),
        tomllib.loads(args.native.read_text(encoding="utf-8")),
    )
    for line in found:
        print(line, file=sys.stderr)
    if found:
        return 1
    print(f"Shared lock check passed: {', '.join(ROOTS)} resolve identically")
    return 0


if __name__ == "__main__":
    sys.exit(main())
