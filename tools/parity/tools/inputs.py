"""The pinned third-party inputs of the parity lanes (``../inputs.json``).

``cargo xtask parity fetch`` puts them where ``path`` says; a lane reads one
only through ``verified``. Standard library only.
"""

import hashlib
import json
import os
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
MANIFEST = ROOT / "tools/parity/inputs.json"
ICU_LIBRARIES = ("icudata", "icuuc", "icui18n")


class InputError(Exception):
    """An input is unknown, absent or not the pinned file."""


def entry(name: str) -> dict:
    """The manifest entry of that name."""
    for item in json.loads(MANIFEST.read_text(encoding="utf-8"))["files"]:
        if item["name"] == name:
            return item
    raise InputError(f"{MANIFEST.name} has no input {name}")


def path(item: dict) -> Path:
    """Where the file of a manifest entry is read."""
    if "cache" in item:
        home = os.environ.get("GRADLE_USER_HOME")
        base = Path(home) if home else Path.home() / ".gradle"
        return base / "caches/modules-2/files-2.1" / item["cache"]
    return ROOT / "build/parity-inputs" / item["url"].rsplit("/", 1)[1]


def verified(name: str) -> Path:
    """The file of that input, whose SHA-256 matches the pin."""
    item = entry(name)
    target = path(item)
    try:
        data = target.read_bytes()
    except OSError:
        raise InputError(
            f"missing pinned artifact {name} {item['version']}; "
            "run `cargo xtask parity fetch`"
        ) from None
    if hashlib.sha256(data).hexdigest() != item["sha256"]:
        raise InputError(f"{target} is not the pinned {name} {item['version']}")
    return target


def icu_libraries(destination: Path) -> tuple[str, dict[str, Path]]:
    """Unpacks the pinned ICU into a scratch directory.

    Returns its major version and the libraries by name, in load order: each
    one needs those before it.
    """
    archive = verified("icu4c")
    version = entry("icu4c")["version"]
    major = version.split(".")[0]
    libraries = {}
    with tarfile.open(archive) as packed:
        for name in ICU_LIBRARIES:
            member = packed.extractfile(f"icu/usr/local/lib/lib{name}.so.{version}")
            libraries[name] = destination / f"lib{name}.so.{major}"
            libraries[name].write_bytes(member.read())
    return major, libraries
