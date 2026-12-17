#!/usr/bin/env python3
"""Run the pinned JVM oracle and check its output against the frozen digest.

The oracle compiles against the pinned DataStore protobuf jars, decodes every
synthetic byte sequence with the JVM and the generated parser, and writes
`build/oracle.bin`. `ehviewer-preferences` tests replay that file.
"""
import os
import pathlib
import subprocess
import sys

import evidence

JAVA = "/usr/lib/jvm/java-25-openjdk-amd64/bin/java"
JAVAC = "/usr/lib/jvm/java-25-openjdk-amd64/bin/javac"


def run(command, environment):
    """Run a tool; its output is shown only when it fails."""
    result = subprocess.run(command, capture_output=True, env=environment, timeout=300, check=False)
    if result.returncode != 0:
        sys.stderr.buffer.write(result.stdout + result.stderr)
        raise SystemExit(f"{command[0]} failed")


def main():
    """Verify pins, build and run the oracle, replay its output, run the unit tests."""
    root = pathlib.Path(__file__).resolve().parents[3]
    lane = root / "tools/parity/jvm-utf8"
    build = pathlib.Path(os.environ.get("JVM_UTF8_BUILD", lane / "build")).resolve()
    build.mkdir(parents=True, exist_ok=True)
    environment = dict(os.environ, TMPDIR=str(build))
    for name in ("JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"):
        environment.pop(name, None)
    pins = evidence.bind(root, lane / "pins.json")
    print(f"{len(pins)} pins match")
    classpath = os.pathsep.join(
        next(name for name in pins if needle in name)
        for needle in ("datastore-preferences-proto", "datastore-preferences-external-protobuf")
    )
    run([JAVAC, "-J-XX:-UsePerfData", f"-J-Djava.io.tmpdir={build}", "-cp", classpath, "-d", str(build), str(lane / "Oracle.java")], environment)
    run(
        [
            JAVA, "-XX:-UsePerfData", f"-Djava.io.tmpdir={build}", "-Xmx256m", "--sun-misc-unsafe-memory-access=allow",
            "-cp", os.pathsep.join([str(build), classpath]), "Oracle", str(build / "oracle.bin"),
            str(root / "tools/parity/datastore-serializer/inputs"),
        ],
        environment,
    )
    print(f"oracle output matches the frozen digest: {evidence.replay(build / 'oracle.bin')} cases")
    run([sys.executable, "-B", str(lane / "test_evidence.py")], environment)
    print("evidence tests passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
