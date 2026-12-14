"""The original Kotlin application, read from the commit that last carried it.

The repository no longer contains the original application (ADR 0012). Lanes
and exporters that bind its sources read them from `ORIGINAL_COMMIT` through
Git, never from the working tree, so a bound source cannot drift.
"""

from __future__ import annotations

import subprocess
import tarfile
import tempfile
from collections.abc import Iterable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The last commit with app/, core/ and the Gradle build of the original
# application. A clone needs this commit (CI checks out the full history).
ORIGINAL_COMMIT = "11c2e80c35a805be571d7fa0cdc7080082be9ae3"


class OriginalError(RuntimeError):
    """The original commit or one of its paths cannot be read."""


def _git(arguments: list[str], root: Path) -> bytes:
    result = subprocess.run(
        ["git", "-C", str(root), *arguments],
        capture_output=True,
        check=False,
    )
    if result.returncode != 0:
        message = result.stderr.decode("utf-8", "replace").strip()
        raise OriginalError(f"git {' '.join(arguments)} failed: {message}")
    return result.stdout


def read_bytes(path: str, root: Path = ROOT) -> bytes:
    """Return one original file's bytes."""
    return _git(["cat-file", "blob", f"{ORIGINAL_COMMIT}:{path}"], root)


def list_files(prefix: str, root: Path = ROOT) -> list[str]:
    """Return the original files under a path, sorted and repository-relative."""
    names = _git(["ls-tree", "-r", "--name-only", ORIGINAL_COMMIT, "--", prefix], root)
    return sorted(names.decode("utf-8").splitlines())


def extract(prefixes: Iterable[str], destination: Path, root: Path = ROOT) -> Path:
    """Write the original files under each prefix into destination.

    Paths keep their repository-relative form, so a lane that reads
    `repo / "app/src/..."` reads the same bytes from the returned directory.
    """
    wanted = sorted(set(prefixes))
    if not wanted:
        raise OriginalError("No original paths requested")
    for prefix in wanted:
        if not list_files(prefix, root):
            raise OriginalError(f"{prefix} is not in the original commit")
    archive = _git(["archive", "--format=tar", ORIGINAL_COMMIT, "--", *wanted], root)
    with tempfile.TemporaryFile() as buffer:
        buffer.write(archive)
        buffer.seek(0)
        with tarfile.open(fileobj=buffer, mode="r:") as tar:
            tar.extractall(destination, filter="data")
    return destination
