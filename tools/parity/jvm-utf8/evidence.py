#!/usr/bin/env python3
"""Hash binding and shape checks for the JVM UTF-8 oracle output."""
import hashlib
import json
import pathlib
import re

GOLDEN_SIZE = 5174663
GOLDEN_CASES = 258862
GOLDEN_HASH = "6ad30e1b16a84cc3a0e4de263fd6e878c9ffa55a32d5f483a02d5b8797a0fc42"
FAMILIES = {
    "empty": 1,
    "single_bytes_exhaustive": 256,
    "two_bytes_exhaustive": 65536,
    "three_byte_leads_all_second_boundary_third": 40960,
    "four_byte_leads_all_second_boundary_truncated_third": 12800,
    "four_byte_leads_all_second_boundary_third_fourth": 128000,
    "all_encoded_surrogates": 2048,
    "adjacent_ascii_error_multibyte_extreme_triples": 9261,
}
REQUIRED_PINS = ("datastore-preferences-proto", "datastore-preferences-external-protobuf", "/bin/java", "/bin/javac", "lib/modules", "libjvm.so", "Oracle.java")


def bounded(path, maximum):
    """Read a file of at most maximum bytes."""
    with pathlib.Path(path).open("rb") as stream:
        result = stream.read(maximum + 1)
    if len(result) > maximum:
        raise ValueError(f"{path} is larger than {maximum} bytes")
    return result


def document(path):
    """Load a JSON document that has no duplicate keys."""

    def unique(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise ValueError("duplicate JSON key")
        return result

    return json.loads(bounded(path, 2097152), object_pairs_hook=unique)


def digest(path):
    """SHA-256 of a file."""
    return hashlib.sha256(bounded(path, 536870912)).hexdigest()


def parse_golden(data, expected_cases):
    """Check the record layout and that UTF-16 units and canonical UTF-8 agree."""
    if data[:4] != b"JU01":
        raise ValueError("bad magic")
    position = 4

    def take(length):
        nonlocal position
        if position + length > len(data):
            raise ValueError("truncated record")
        result = data[position:position + length]
        position += length
        return result

    count = 0
    while True:
        length = take(1)[0]
        if length == 255:
            if int.from_bytes(take(4), "big") != count or count != expected_cases or position != len(data):
                raise ValueError("bad trailer")
            return count
        if length > 64 or count >= expected_cases:
            raise ValueError("bad record")
        take(length)
        units = take(1)[0]
        if units > 64:
            raise ValueError("bad unit count")
        utf16 = take(units * 2)
        canonical = take(int.from_bytes(take(2), "big"))
        if utf16.decode("utf-16-be").encode("utf-8") != canonical:
            raise ValueError("UTF-16 and UTF-8 disagree")
        count += 1


def replay(path):
    """Check the oracle output against its digest and record layout."""
    data = bounded(path, GOLDEN_SIZE)
    if len(data) != GOLDEN_SIZE or hashlib.sha256(data).hexdigest() != GOLDEN_HASH:
        raise ValueError("oracle output differs from the pinned digest")
    return parse_golden(data, GOLDEN_CASES)


def frozen(path):
    """Check that the descriptor agrees with the pinned digest, count and families."""
    result = document(path)
    if result.get("sha256") != GOLDEN_HASH or result.get("byte_length") != GOLDEN_SIZE or result.get("cases") != GOLDEN_CASES:
        raise ValueError("descriptor differs from the pinned oracle output")
    if result.get("families") != FAMILIES or sum(FAMILIES.values()) != GOLDEN_CASES:
        raise ValueError("descriptor families differ")


def bind(root, manifest_path):
    """Check every pinned file hash; return the pins."""
    files = document(manifest_path)["files"]
    for name, expected in files.items():
        path = pathlib.Path(name)
        if not re.fullmatch("[a-f0-9]{64}", expected) or ".." in path.parts:
            raise ValueError(f"bad pin {name}")
        if digest(path if path.is_absolute() else root / path) != expected:
            raise ValueError(f"{name} differs from its pin")
    for needle in REQUIRED_PINS:
        if not any(needle in name for name in files):
            raise ValueError(f"missing pin {needle}")
    frozen(root / "tools/parity/jvm-utf8/frozen-jvm.json")
    return files
