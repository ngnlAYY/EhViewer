#!/usr/bin/env python3
"""Regenerate the DataStore 1.2.1 serializer oracle corpus and compare it byte for byte.

Runs SerializerOracle.java against the pinned serializer classes from the local
Gradle cache on the host JDK. Inputs are synthetic; no application data is read.
Any artifact, classes.jar or output drift fails closed. --update rewrites
cases.tsv after the pins pass, for a deliberate oracle change.
"""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[2]
GOLDENS = ROOT / "native/parity/preferences/goldens"
CACHE = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle")) / "caches/modules-2/files-2.1"

# Cache-relative path, SHA-256 and, for AARs, the SHA-256 of their classes.jar.
ARTIFACTS = (
    (
        "androidx.datastore/datastore-core-android/1.2.1/32af822bae994f6308e987ac8c9d4e507de72fc5/datastore-core.aar",
        "435edad7bcb1fbb1a2a46de7be4d6daf299479b3328ebf757ebdfe02810cbdd8",
        "2d12ade6baf02b40b964d2e3e5d4b2107c21a85697ab10cc2a45f30720a48b07",
    ),
    (
        "androidx.datastore/datastore-preferences-core-android/1.2.1/1c6a56a2802d44f6d451101eed3420488a75ca85/datastore-preferences-core.aar",
        "48c2235e576fb015f861726e79ee9474948e37da31d2c887c16ebeb46817059f",
        "490440d7d831252293b51c700415c16dc6757323cd7353a468e0952fdda2dd14",
    ),
    (
        "androidx.datastore/datastore-core-okio-jvm/1.2.1/16e01a0603ce8cf206b21a304ff1ded7a9bff1da/datastore-core-okio-jvm-1.2.1.jar",
        "7ade6239a67674834f5724428e772c4176229ed30be253ac7e52082a2907ee05",
        None,
    ),
    (
        "androidx.datastore/datastore-preferences-proto/1.2.1/5d062b556fb45141138c3d86284bbdcbe07cc770/datastore-preferences-proto-1.2.1.jar",
        "d9bbd94f78e9a6c93308eed26b8a7ed46b1f128a19c282fe36f96804e9d7c184",
        None,
    ),
    (
        "androidx.datastore/datastore-preferences-external-protobuf/1.2.1/200a891fd29602b4bcff8e197d243a372fb026d5/datastore-preferences-external-protobuf-1.2.1.jar",
        "4f09ba7fca2a073a5c5527a9b637582b93e262c2b6a89977c584d28cea838ebc",
        None,
    ),
    (
        "com.squareup.okio/okio-jvm/3.17.0/a12d684ec0df9541b3869ae60a4a5257fd3613df/okio-jvm-3.17.0.jar",
        "3b13dcc3e1573047c2d507fc4f7fcb0bb0cbcd9d395da21d20e09406e2cd6a73",
        None,
    ),
    (
        "org.jetbrains.kotlin/kotlin-stdlib/2.4.0/4e9f4b531dce5c7dee58ed2de9a8b9a763c8dc6c/kotlin-stdlib-2.4.0.jar",
        "ccb14ff83fabcb11458b798dbc9824748ccdffeec79c9aba789e6ed1cda86b1c",
        None,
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


def classpath(scratch: Path) -> list[str]:
    entries = []
    for index, (relative, digest, classes_digest) in enumerate(ARTIFACTS):
        artifact = CACHE / relative
        if not artifact.is_file():
            raise SystemExit(f"missing pinned artifact: {relative}")
        if sha256(artifact.read_bytes()) != digest:
            raise SystemExit(f"artifact drift: {relative}")
        if classes_digest is None:
            entries.append(str(artifact))
            continue
        with zipfile.ZipFile(artifact) as archive:
            classes = archive.read("classes.jar")
        if sha256(classes) != classes_digest:
            raise SystemExit(f"classes.jar drift: {relative}")
        extracted = scratch / f"aar-{index}.jar"
        extracted.write_bytes(classes)
        entries.append(str(extracted))
    return entries


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="rewrite cases.tsv")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="datastore-serializer-") as name:
        scratch = Path(name)
        jars = os.pathsep.join(classpath(scratch))
        classes = scratch / "classes"
        subprocess.run(
            [tool("javac"), "-Xlint:-unchecked", "-cp", jars, "-d", str(classes), str(LANE / "SerializerOracle.java")],
            check=True,
        )
        output = scratch / "cases.tsv"
        subprocess.run(
            [tool("java"), "-XX:-UsePerfData", "-cp", os.pathsep.join([str(classes), jars]),
             "SerializerOracle", str(GOLDENS), str(output)],
            check=True,
            stderr=subprocess.DEVNULL,
        )
        generated = output.read_bytes()
    committed = LANE / "cases.tsv"
    if args.update:
        committed.write_bytes(generated)
        print(f"wrote {len(generated.splitlines()) - 1} cases")
        return 0
    expected = committed.read_bytes()
    if generated != expected:
        old, new = expected.splitlines(), generated.splitlines()
        names = {line.split(b"\t", 1)[0] for line in set(old) ^ set(new)}
        print(f"oracle drift: {len(old) - 1} committed, {len(new) - 1} generated cases; differing: "
              + ", ".join(sorted(n.decode() for n in names)[:10]), file=sys.stderr)
        return 1
    print(f"DataStore serializer oracle: {len(generated.splitlines()) - 1} cases match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
