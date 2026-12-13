#!/usr/bin/env python3
"""Regenerate the Ktor 3.5.0 cookie codec oracle cases and compare them byte for byte.

Runs Oracle.java over inputs.tsv against the pinned Ktor, kotlinx-io,
kotlinx-serialization and Kotlin stdlib jars from the local Gradle cache on the
host JDK. Inputs are synthetic. Artifact or output drift fails closed. --update
rewrites the committed cases after the pins pass, for a deliberate change.
"""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[2]
CASES = ROOT / "app/src/main/rust/crates/net/test_data/ktor_cookies.tsv"
CACHE = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle")) / "caches/modules-2/files-2.1"

# Cache-relative path and SHA-256 of each jar the oracle loads.
ARTIFACTS = (
    (
        "io.ktor/ktor-http-jvm/3.5.0/fa0ea5826b757e0cb3245acb6367c46211bfe33b/ktor-http-jvm-3.5.0.jar",
        "2babac355de364c473b27b060d1c810fc2f83ed6e44822eabc6c3f46adf155a3",
    ),
    (
        "io.ktor/ktor-utils-jvm/3.5.0/1f08480b0d2c5effd77efd84dc2ca71332fdd09/ktor-utils-jvm-3.5.0.jar",
        "214200f074afe9d4b915d347397b5c1f768fbdd10ead7192e8adfd662dd4a72f",
    ),
    (
        "io.ktor/ktor-io-jvm/3.5.0/2e0a1d6b645dd541c6ce2c2ee6f7fc9631f45484/ktor-io-jvm-3.5.0.jar",
        "ca9f9443479204fe97a00bd53bc3dee5b0514c1a088e9df1e0e4d4ccfc605e51",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-io-core-jvm/0.9.0/7f7536f8f057ffc7f79375714e9730c4b8bdd7c9/kotlinx-io-core-jvm-0.9.0.jar",
        "338872148faa4a44acc9bfa91343813d51784e8d47f005ad4406647297f85041",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-io-bytestring-jvm/0.9.0/e73a7915234a8ea7954f32b715ef8e42b02f66a3/kotlinx-io-bytestring-jvm-0.9.0.jar",
        "43a8c9d7c5460622c4ffe7e7c9443736af1a69183316b532de78a9aafa86b636",
    ),
    (
        "org.jetbrains.kotlinx/kotlinx-serialization-core-jvm/1.11.0/c1905c9bf7452b045d5af9248835abe64ddad6bf/kotlinx-serialization-core-jvm-1.11.0.jar",
        "f4a801c647d4351327cd9e1ac4113e2be9ea37a64ab0abae269c25a52e28f35d",
    ),
    (
        "org.jetbrains.kotlin/kotlin-stdlib/2.4.0/4e9f4b531dce5c7dee58ed2de9a8b9a763c8dc6c/kotlin-stdlib-2.4.0.jar",
        "ccb14ff83fabcb11458b798dbc9824748ccdffeec79c9aba789e6ed1cda86b1c",
    ),
)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def tool(name: str) -> str:
    home = os.environ.get("JAVA_HOME")
    path = Path(home) / "bin" / name if home else shutil.which(name)
    if not path or not Path(path).is_file():
        raise SystemExit(f"{name} not found; set JAVA_HOME")
    return str(path)


def classpath() -> list[str]:
    entries = []
    for relative, digest in ARTIFACTS:
        artifact = CACHE / relative
        if not artifact.is_file():
            raise SystemExit(f"missing pinned artifact: {relative}")
        if sha256(artifact.read_bytes()) != digest:
            raise SystemExit(f"artifact drift: {relative}")
        entries.append(str(artifact))
    return entries


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="rewrite the committed cases")
    args = parser.parse_args()
    jars = os.pathsep.join(classpath())
    with tempfile.TemporaryDirectory(prefix="ktor-cookies-") as name:
        scratch = Path(name)
        classes = scratch / "classes"
        subprocess.run([tool("javac"), "-cp", jars, "-d", str(classes), str(LANE / "Oracle.java")], check=True)
        output = scratch / "cases.tsv"
        subprocess.run(
            [tool("java"), "-XX:-UsePerfData", "-cp", os.pathsep.join([str(classes), jars]),
             "Oracle", str(LANE / "inputs.tsv"), str(output)],
            check=True,
        )
        generated = output.read_bytes()
    count = len(generated.splitlines()) - 1
    if args.update:
        CASES.write_bytes(generated)
        print(f"wrote {count} cases")
        return 0
    expected = CASES.read_bytes()
    if generated != expected:
        old, new = expected.splitlines(), generated.splitlines()
        differing = sorted({line.split(b"\t", 2)[1].decode() for line in set(old) ^ set(new) if b"\t" in line})
        print(f"oracle drift: {len(old) - 1} committed, {count} generated cases; differing inputs: "
              + ", ".join(differing[:10]), file=sys.stderr)
        return 1
    print(f"Ktor cookie oracle: {count} cases match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
