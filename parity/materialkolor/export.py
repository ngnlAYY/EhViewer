#!/usr/bin/env python3
"""Generate the wallpaper color scheme oracle cases from the compiled materialkolor classes.

On Android 8.1 to 11 the original application builds its color scheme with
materialkolor 4.1.1's `dynamicColorScheme(primary, isDark, isAmoled, secondary,
tertiary)`. This lane compiles MaterialKolorOracle.java against the pinned
compiled classes, runs it on the host JDK and writes
crates/ehviewer-theme/test_data/materialkolor-cases.tsv, which the Rust HCT,
tonal palette and scheme code replays.

The oracle calls the compiled public entry point itself, with the call's own
arguments and every other parameter at its default (through the synthetic
`$default` method and the default mask this driver derives from the pinned
sources), so the defaults are the library's. Its classes need the Compose
runtime, graphics and animation classes the library links against; the driver
pins those AARs too.

Nothing is downloaded unless --fetch is given; a missing or changed artifact,
tool or source shape fails closed. --check regenerates in a temporary directory
and compares bytes; it never rewrites.
"""

import argparse
import importlib.util
import io
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

LANE = Path(__file__).resolve().parent
ROOT = LANE.parents[1]


def _load(name: str, relative: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / relative)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {relative}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


cam = _load("material3_cam", "parity/material3-cam/export.py")
colors = cam.colors

OUTPUT = ROOT / "crates/ehviewer-theme/test_data/materialkolor-cases.tsv"
ORACLE = LANE / "MaterialKolorOracle.java"
WORK = ROOT / "build/materialkolor"
CENTRAL = "https://repo1.maven.org/maven2/com/materialkolor/"
GOOGLE = "https://dl.google.com/dl/android/maven2/androidx/"
ALPHA02 = "1.12.0-alpha02"


def _compose(group: str, module: str, cache_directory: str, cache_name: str, sha256: str) -> "colors.Artifact":
    """A Compose 1.12.0-alpha02 AAR of Google Maven and its Gradle cache copy."""
    return colors.Artifact(
        f"{module}-{ALPHA02}.aar",
        f"{GOOGLE}compose/{group}/{module}/{ALPHA02}/{module}-{ALPHA02}.aar",
        sha256,
        f"androidx.compose.{group}/{module}/{ALPHA02}/{cache_directory}/{cache_name}.aar",
    )


KOLOR_SOURCES = colors.Artifact(
    "material-kolor-android-4.1.1-sources.jar",
    CENTRAL + "material-kolor-android/4.1.1/material-kolor-android-4.1.1-sources.jar",
    "eb28a84012f1c19d44018913e87bd1772aa41152b615bfec19973d8368e1b39c",
)
UTILITIES_SOURCES = colors.Artifact(
    "material-color-utilities-android-4.1.1-sources.jar",
    CENTRAL + "material-color-utilities-android/4.1.1/material-color-utilities-android-4.1.1-sources.jar",
    "3d2afbde92d4cea8d75fb79f59b159b62a5d79dda5b6061a1204c7e41bb21293",
)
KOLOR_AAR = colors.Artifact(
    "material-kolor-android-4.1.1.aar",
    CENTRAL + "material-kolor-android/4.1.1/material-kolor-android-4.1.1.aar",
    "6ebc87c300d2f39df8d112d30251156729ce1ac380f09537ed6262fd39e4a431",
    "com.materialkolor/material-kolor-android/4.1.1/a087906b7fba7a9f52e8201171ff7709e3d5de3a/material-kolor.aar",
)
UTILITIES_AAR = colors.Artifact(
    "material-color-utilities-android-4.1.1.aar",
    CENTRAL + "material-color-utilities-android/4.1.1/material-color-utilities-android-4.1.1.aar",
    "2f9d52786bc9a12a893ddeee28bf79798e116fe3ec447f3bfe28dc720913a5c1",
    "com.materialkolor/material-color-utilities-android/4.1.1/969011a9a4f37114ced26abf87e80db3a203570f/material-color-utilities.aar",
)
# The Compose classes the compiled entry point loads: the Material 3 ColorScheme
# and the graphics, runtime and animation classes below it.
COMPOSE_AARS = (
    colors.MATERIAL3_AAR,
    _compose("ui", "ui-graphics-android", "bb0360132761160c4a14542f2ab08434bf2c3b48", "ui-graphics",
             "25b47b7881428f26b1b3f7a28899f7515a227c34847a0d4529cf7fc9634cb986"),
    _compose("runtime", "runtime-android", "f273e02bc277e65dc6f4ec4951486451b77dc17", "runtime",
             "705ba4c0a1576c3ecca5c310ed695c472c0f5683fe3a1574426a6093abbb7869"),
    _compose("runtime", "runtime-annotation-android", "e32ba54603f63372316f35c16346768873d324f6", "runtime-annotation",
             "8aa9877071b6b3d59deb0e5dc36626acbf585941b0795b3e35c6aaa88fb18134"),
    _compose("ui", "ui-unit-android", "d5834975ac38875fde3c554ec07fae5c64d0b699", "ui-unit",
             "382d86b9299700074b1b9913cc030cdb706cf312090a7b05768eec7c916f3aa4"),
    _compose("ui", "ui-geometry-android", "556aebc291db24fa2447abf218a8b040895cef52", "ui-geometry",
             "2132c64ec0d20fae27dcb8340e816ac6db542cf903b2b8322c89910939444a04"),
    _compose("ui", "ui-util-android", "9c9ffdd893ce9d486a6be65db09ca3f10e861b09", "ui-util",
             "de3ac11af4fb49995cea98012486cbfe3b2fa3531c0be9c9e8f716970a5791d2"),
    _compose("animation", "animation-core-android", "d58248f4250b39d9c47a9c3008a1f46568ddfc12", "animation-core",
             "852ac46931d528a50c3c633ef6127200fec0c0459ee2c4a63cfe62a48e0e58b8"),
)
COLLECTION_JAR = colors.Artifact(
    "collection-jvm-1.5.0.jar",
    GOOGLE + "collection/collection-jvm/1.5.0/collection-jvm-1.5.0.jar",
    "70b35924e4babcdffa37d0e575ee039c56a2d97123342624c48b603233704341",
    "androidx.collection/collection-jvm/1.5.0/7ba2c69414d46ebc2dd76598bdd0a75c54281a57/collection-jvm-1.5.0.jar",
)
SOURCES = (KOLOR_SOURCES, UTILITIES_SOURCES)
AARS = (KOLOR_AAR, UTILITIES_AAR, *COMPOSE_AARS)
JARS = (COLLECTION_JAR, cam.KOTLIN_STDLIB)
ARTIFACTS = (*SOURCES, *AARS, *JARS)

ENTRY_POINT = "commonMain/com/materialkolor/DynamicColorScheme.kt"
SPEC_VERSION = "commonMain/com/materialkolor/dynamiccolor/ColorSpec.kt"
DYNAMIC_SCHEME = "commonMain/com/materialkolor/scheme/DynamicScheme.kt"
CONTRAST = "commonMain/com/materialkolor/Contrast.kt"
# The arguments the original application passes; every other parameter stays at its default.
APP_ARGUMENTS = ("primary", "isDark", "isAmoled", "secondary", "tertiary")
# What the Rust port assumes of those defaults.
EXPECTED_DEFAULTS = {
    "neutral": "null",
    "neutralVariant": "null",
    "error": "null",
    "style": "PaletteStyle.TonalSpot",
    "contrastLevel": "Contrast.Default.value",
    "specVersion": "ColorSpec.SpecVersion.Default",
    "platform": "DynamicScheme.Platform.Default",
    "modifyColorScheme": "null",
}
# The value each of those defaults resolves to, as the pinned sources spell it.
EXPECTED_FACTS = (
    (SPEC_VERSION, "public val Default: SpecVersion = SPEC_2021"),
    (DYNAMIC_SCHEME, "public val Default: Platform = PHONE"),
    (CONTRAST, "Default(0.0),"),
)


class LaneError(ValueError):
    """An input is missing or changed, or a tool failed."""


def entry_point_parameters(source: str) -> list[tuple[str, str | None]]:
    """The parameters of the non-composable `dynamicColorScheme(primary: Color, ...)`.

    Each is the name and the source text of its default value, if it has one.
    """
    match = re.search(r"public fun dynamicColorScheme\(\s*primary: Color,(.*?)\n\): ColorScheme", source, re.DOTALL)
    if match is None:
        raise LaneError("dynamicColorScheme(primary: Color, ...) not found in the sources")
    parameters: list[tuple[str, str | None]] = [("primary", None)]
    for line in match.group(1).splitlines():
        text = line.strip().removesuffix(",")
        if not text:
            continue
        declaration, _, default = text.partition(" = ")
        name, separator, _ = declaration.partition(":")
        if not separator:
            raise LaneError(f"unreadable parameter {text!r}")
        parameters.append((name.strip(), default.strip() or None))
    return parameters


def default_mask(parameters: list[tuple[str, str | None]], supplied: tuple[str, ...]) -> int:
    """The Kotlin default mask: bit i is set for each omitted parameter i, which must have a default."""
    names = [name for name, _ in parameters]
    if any(name not in names for name in supplied):
        raise LaneError("the call passes a parameter the entry point lacks")
    mask = 0
    for index, (name, default) in enumerate(parameters):
        if name in supplied:
            continue
        if default is None:
            raise LaneError(f"parameter {name} has no default")
        mask |= 1 << index
    return mask


def check_defaults(sources: dict[str, str]) -> int:
    """Require the pinned defaults the Rust port assumes; the default mask of the call."""
    parameters = entry_point_parameters(sources[ENTRY_POINT])
    defaults = {name: default for name, default in parameters if name not in APP_ARGUMENTS}
    if defaults != EXPECTED_DEFAULTS:
        raise LaneError(f"the entry point's defaults changed: {defaults}")
    for path, fact in EXPECTED_FACTS:
        if fact not in sources[path]:
            raise LaneError(f"{path} no longer contains {fact!r}")
    return default_mask(parameters, APP_ARGUMENTS)


def read_sources(paths: dict["colors.Artifact", Path]) -> dict[str, str]:
    """The source files the defaults are read from."""
    sources: dict[str, str] = {}
    for artifact, wanted in ((KOLOR_SOURCES, (ENTRY_POINT, CONTRAST)), (UTILITIES_SOURCES, (SPEC_VERSION, DYNAMIC_SCHEME))):
        with zipfile.ZipFile(paths[artifact]) as archive:
            for name in wanted:
                sources[name] = archive.read(name).decode("utf-8")
    return sources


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
    mask = check_defaults(read_sources(paths))
    with tempfile.TemporaryDirectory(prefix="materialkolor-") as name:
        scratch = Path(name)
        jars = []
        for artifact in AARS:
            jar = scratch / f"{artifact.name}.jar"
            jar.write_bytes(zipfile.ZipFile(io.BytesIO(paths[artifact].read_bytes())).read("classes.jar"))
            jars.append(str(jar))
        jars.extend(str(paths[artifact]) for artifact in JARS)
        classpath = os.pathsep.join(jars)
        built = scratch / "built"
        subprocess.run([cam.tool("javac"), "-cp", classpath, "-d", str(built), str(ORACLE)], check=True)
        output = scratch / "cases.tsv"
        subprocess.run(
            [cam.tool("java"), "-XX:-UsePerfData", "-cp", os.pathsep.join([str(built), classpath]),
             "MaterialKolorOracle", str(output), str(mask)],
            check=True,
            stderr=subprocess.DEVNULL,
        )
        return output.read_bytes()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="regenerate in a temporary directory and compare, never write")
    parser.add_argument("--fetch", action="store_true", help="download missing pinned artifacts")
    parser.add_argument("--work", type=Path, default=WORK)
    parser.add_argument("--cache-root", type=Path, default=colors.GRADLE_CACHE)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    try:
        content = generate(args.work, args.cache_root, args.fetch)
        if args.check:
            if not args.output.is_file() or args.output.read_bytes() != content:
                raise LaneError("the committed materialkolor cases drifted from the compiled classes")
        else:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_bytes(content)
    except (OSError, KeyError, LaneError, colors.SourceError, zipfile.BadZipFile, subprocess.CalledProcessError) as error:
        print(f"FAIL: {error}")
        return 1
    cases = sum(1 for line in content.splitlines() if not line.startswith(b"#"))
    print(f"PASS: {cases} materialkolor cases match" if args.check else f"Wrote {args.output} ({cases} records)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
