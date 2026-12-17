#!/usr/bin/env python3
"""Write the libraries the application is built from, with their licenses.

The list is the normal-dependency closure of the `ehviewer` package on the
Android target, without the workspace's own crates, as one line per library:
name, version, license expression and web page, separated by tabs. The
application embeds the file; --check compares it and never rewrites it.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "rust/apps/ehviewer/licenses.tsv"
PACKAGE = "ehviewer"
TARGET = "aarch64-linux-android"


def libraries(metadata, root=PACKAGE, workspace=ROOT):
    """The sorted rows of the libraries `root` depends on, from `cargo metadata`."""

    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    start = next(i for i, package in packages.items() if package["name"] == root)
    seen = {start}
    pending = [start]
    while pending:
        for dependency in nodes[pending.pop()]["deps"]:
            normal = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if normal and dependency["pkg"] not in seen:
                seen.add(dependency["pkg"])
                pending.append(dependency["pkg"])
    rows = []
    for identifier in seen:
        package = packages[identifier]
        manifest = Path(package["manifest_path"])
        if manifest.is_relative_to(workspace / "rust/crates") or manifest.is_relative_to(
            workspace / "rust/apps"
        ):
            continue
        site = package.get("homepage") or package.get("repository") or ""
        rows.append(
            (
                package["name"],
                package["version"],
                package.get("license") or "",
                site,
            )
        )
    return sorted(rows, key=lambda row: (row[0].lower(), row[1]))


def render(rows):
    """The file text of `rows`."""

    return "".join("\t".join(row) + "\n" for row in rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without writing")
    arguments = parser.parse_args()
    output = subprocess.run(
        [
            "cargo",
            "metadata",
            "--format-version=1",
            "--locked",
            "--filter-platform",
            TARGET,
        ],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    text = render(libraries(json.loads(output)))
    if arguments.check:
        if OUTPUT.read_text(encoding="utf-8") != text:
            sys.exit(f"{OUTPUT.relative_to(ROOT)} is stale; run tools/scripts/export_licenses.py")
        return
    OUTPUT.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
