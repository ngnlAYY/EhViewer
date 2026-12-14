#!/usr/bin/env python3
"""Generate the CAM16 oracle cases from the compiled Material 3 classes.

The original application's dynamic colors on Android 12 to 13 move a system
color to another L* through Material 3's internal CAM16 classes. This lane
compiles CamOracle.java against the classes.jar of the pinned Material 3 AAR
(the one parity/material3-colors reads) and the pinned kotlin-stdlib, runs it on
the host JDK and writes crates/ehviewer-theme/test_data/cam-cases.tsv, which the
Rust CAM port replays bit for bit.

Nothing is downloaded unless --fetch is given; a missing or changed artifact,
tool or javap shape fails closed. --check regenerates in a temporary directory
and compares bytes; it never rewrites.
"""

import argparse
import importlib.util
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[1]
_SPEC = importlib.util.spec_from_file_location("material3_colors", ROOT / "parity/material3-colors/export.py")
colors = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(colors)

OUTPUT = ROOT / "crates/ehviewer-theme/test_data/cam-cases.tsv"
ORACLE = LANE / "CamOracle.java"
KOTLIN_STDLIB = colors.Artifact(
    "kotlin-stdlib-2.4.0.jar",
    "https://repo1.maven.org/maven2/org/jetbrains/kotlin/kotlin-stdlib/2.4.0/kotlin-stdlib-2.4.0.jar",
    "ccb14ff83fabcb11458b798dbc9824748ccdffeec79c9aba789e6ed1cda86b1c",
    "org.jetbrains.kotlin/kotlin-stdlib/2.4.0/4e9f4b531dce5c7dee58ed2de9a8b9a763c8dc6c/kotlin-stdlib-2.4.0.jar",
)
ARTIFACTS = (colors.MATERIAL3_AAR, KOTLIN_STDLIB)
COLOR_PATH = "androidx/compose/material3/internal/colorUtil"
SET_LUMINANCE = "setLuminance-DxMtmZc"
# The call sequence and constants of the compiled setLuminance, which
# CamOracle.setLuminance restates on Int colors.
SET_LUMINANCE_CALLS = (
    f"{COLOR_PATH}/CamUtils.INSTANCE",
    f"{COLOR_PATH}/CamUtils.argbFromLstar:(D)I",
    "androidx/compose/ui/graphics/ColorKt.Color:(I)J",
    f"{COLOR_PATH}/Cam.Companion",
    'androidx/compose/ui/graphics/ColorKt."toArgb-8_81llA":(J)I',
    f"{COLOR_PATH}/Cam$Companion.fromInt:(I)L{COLOR_PATH}/Cam;",
    f"{COLOR_PATH}/Cam.Companion",
    f"{COLOR_PATH}/Cam.getHue:()F",
    f"{COLOR_PATH}/Cam.getChroma:()F",
    f"{COLOR_PATH}/Cam$Companion.getInt:(FFF)I",
    "androidx/compose/ui/graphics/ColorKt.Color:(I)J",
)
SET_LUMINANCE_CONSTANTS = ("double 1.0E-4d", "double 99.9999d")
REQUIRED_OPCODES = ("dcmpg", "dcmpl", "ior")


class LaneError(ValueError):
    """An input is missing or changed, or a tool failed."""


def tool(name: str) -> str:
    home = os.environ.get("JAVA_HOME")
    path = Path(home) / "bin" / name if home else shutil.which(name)
    if not path or not Path(path).is_file():
        raise LaneError(f"{name} not found; set JAVA_HOME")
    return str(path)


def check_set_luminance(javap_output: str) -> None:
    """The compiled setLuminance must still be the sequence CamOracle restates."""
    match = re.search(
        rf"^  public static final long {re.escape(SET_LUMINANCE)}\(long, float\);\n    Code:\n(.*?)\n\n",
        javap_output,
        re.MULTILINE | re.DOTALL,
    )
    if match is None:
        raise LaneError("setLuminance not found in the AAR")
    body = match.group(1)
    calls = [
        target.split(":", 1)[0] if kind == "Field" else target
        for kind, target in re.findall(
            r"^\s*\d+: (?:invoke\w+|getstatic)\s+#\d+\s+// (Method|Field) (\S+)", body, re.MULTILINE
        )
    ]
    if tuple(calls) != SET_LUMINANCE_CALLS:
        raise LaneError("compiled setLuminance changed its call sequence; review CamOracle.setLuminance")
    if tuple(re.findall(r"// (double [\w.-]+)$", body, re.MULTILINE)) != SET_LUMINANCE_CONSTANTS:
        raise LaneError("compiled setLuminance changed its thresholds")
    if not set(REQUIRED_OPCODES) <= set(re.findall(r"^\s*\d+: (\w+)", body, re.MULTILINE)):
        raise LaneError("compiled setLuminance changed its comparisons")


def generate(work: Path, cache: Path, fetch: bool) -> bytes:
    """Compile and run the oracle; the bytes of its case file."""
    paths = {artifact: colors.artifact_path(artifact, work, cache) for artifact in ARTIFACTS}
    if fetch:
        for artifact, path in paths.items():
            colors.fetch(artifact, path)
    for artifact, path in paths.items():
        if not path.is_file():
            raise LaneError(f"missing pinned artifact {artifact.name}; run with --fetch once")
        colors.require_sha(path.read_bytes(), artifact.sha256, artifact.name)
    with tempfile.TemporaryDirectory(prefix="material3-cam-") as name:
        scratch = Path(name)
        classes_jar = scratch / "classes.jar"
        classes_jar.write_bytes(zipfile.ZipFile(io.BytesIO(paths[colors.MATERIAL3_AAR].read_bytes())).read("classes.jar"))
        check_set_luminance(
            subprocess.check_output(
                [tool("javap"), "-c", "-p", "-classpath", str(classes_jar), "androidx.compose.material3.DynamicTonalPaletteKt"],
                text=True,
            )
        )
        jars = os.pathsep.join([str(classes_jar), str(paths[KOTLIN_STDLIB])])
        built = scratch / "built"
        subprocess.run([tool("javac"), "-cp", jars, "-d", str(built), str(ORACLE)], check=True)
        output = scratch / "cases.tsv"
        subprocess.run(
            [tool("java"), "-XX:-UsePerfData", "-cp", os.pathsep.join([str(built), jars]), "CamOracle", str(output)],
            check=True,
            stderr=subprocess.DEVNULL,
        )
        return output.read_bytes()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="regenerate in a temporary directory and compare, never write")
    parser.add_argument("--fetch", action="store_true", help="download missing pinned artifacts")
    parser.add_argument("--work", type=Path, default=colors.WORK)
    parser.add_argument("--cache-root", type=Path, default=colors.GRADLE_CACHE)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    try:
        content = generate(args.work, args.cache_root, args.fetch)
        if args.check:
            if not args.output.is_file() or args.output.read_bytes() != content:
                raise LaneError("the committed CAM cases drifted from the compiled classes")
        else:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_bytes(content)
    except (OSError, KeyError, LaneError, colors.SourceError, subprocess.CalledProcessError) as error:
        print(f"FAIL: {error}")
        return 1
    cases = sum(1 for line in content.splitlines() if not line.startswith(b"#"))
    print(f"PASS: {cases} CAM cases match" if args.check else f"Wrote {args.output} ({cases} records)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
