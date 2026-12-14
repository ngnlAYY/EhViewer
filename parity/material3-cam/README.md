# CAM16 oracle

Evidence that `ehviewer-theme`'s `cam` module reproduces the CAM16 functions
the original application's dynamic colors on Android 12 to 13 call when they
move a system color to another L* (`setLuminance` of
`androidx.compose.material3:material3-android:1.5.0-alpha19`).

`CamOracle.java` is compiled against the `classes.jar` of the pinned Material 3
AAR (the artifact `parity/material3-colors` pins; Kotlin `internal` is public in
bytecode) and the pinned `kotlin-stdlib-2.4.0.jar`, and runs on the host JDK
(`JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64`). It calls the compiled
`Cam.Companion.fromInt` and `getInt`, `CamUtils.argbFromLstar`, `yFromLstar` and
`xyzFromInt`, `HctSolver.solveToInt` and the default `Frame`, and reads the
solver's tables by reflection. `export.py` writes the case file
`crates/ehviewer-theme/test_data/cam-cases.tsv`:
tab-separated records, floats and doubles as raw IEEE bits in hex, colors as
eight hex digits.

| Record | Columns after the kind |
| --- | --- |
| `frame` | the twelve factors of the default viewing conditions (`n aw nbb ncb c nc rgbD0 rgbD1 rgbD2 fl flRoot z`) |
| `table` | name, comma-separated doubles: `critical_planes` and the two solver matrices |
| `cam` | ARGB, then `hue chroma j m s jstar astar bstar` |
| `xyz` | ARGB, then `x y z` |
| `y_from_lstar`, `argb_from_lstar` | L*, result |
| `set_luminance` | ARGB, L*, result |
| `get_int` | hue, chroma, L* (floats), result |
| `solve` | hue, chroma, L* (doubles), result |

About 12,500 records. Colors: the 6x6x6 cube, the edge values 0, 1, 127, 128,
254 and 255, every gray, the axis and face sweeps, Material seed colors, 700
seeded random colors and colors with alpha. L* values: 98, 96, 94, 92, 87, 24,
22, 17, 12, 6 and 4 (the ones the palette sets), 0, 100, 0.00005, `0.0001f`,
`99.9999f`, 99.99995, negative and above-100 values, NaN, and interior values.
The solver records cover hues from -400 to 1e5 degrees, chroma 0 to 300 (including
unreachable chroma, which takes the bisection path) and every L* above.

`crates/ehviewer-theme/src/cam/tests.rs` replays every record against the Rust
port and compares floats and doubles by bits; the dynamic scheme tests in
`src/color/tests.rs` read `set_luminance` records for the neutral surfaces.

```sh
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/material3-cam/export.py --fetch --check
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/material3-cam/export.py --check   # offline
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/material3-cam/export.py           # regenerate after review
```

The driver finds the AAR and the Kotlin standard library in the Gradle cache or
in `build/material3-colors/`, checks their SHA-256, and fails closed when one is
missing. `--fetch` is the only network access: it downloads a missing pinned
artifact (the AAR from Google Maven, the standard library from Maven Central),
keeping the bytes only when the hash matches; CI runs it so the lane needs no
Gradle cache. `--check` regenerates the case file in a temporary directory and
compares bytes.

`setLuminance` itself takes and returns Compose `Color` values, whose classes
(`ui-graphics`) are not on the class path. The oracle restates its six
statements on `Int` colors; the driver disassembles the compiled
`setLuminance-DxMtmZc` with `javap` and requires its call sequence, its two
thresholds (`1.0E-4` and `99.9999`) and its comparisons to be exactly those the
oracle restates. In the pinned `ui-graphics` sources `Color(Int)` stores `color.toULong() shl 32` and
`toArgb()` of an sRGB color returns `value shr 32`, so both are the identity on
the 32 bits.

Not covered: the case file records the JDK's `Math.pow`, `sin`, `cos`, `atan2`,
`exp`, `cbrt` and `log` (the header names the JDK feature version, and
`--check` fails on a different one); Android's runtime may differ from the JDK in
the last bit of those functions, and the Rust port uses the platform's `libm`. The
non-default viewing-condition code of the compiled `Cam` (`viewed`, `findCamByJ`)
is unreachable from `setLuminance` and is not ported.
