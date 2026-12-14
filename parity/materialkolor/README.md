# Wallpaper color scheme oracle

Evidence that `ehviewer-theme` reproduces the color scheme the original
application builds from the wallpaper colors on Android 8.1 to 11:
materialkolor 4.1.1's `dynamicColorScheme(primary, isDark, isAmoled, secondary,
tertiary)` with every other parameter at its default (`ui/theme/Theme.kt` at
`ORIGINAL_COMMIT`). The Rust side is `hct` (HCT, tonal palettes) and `scheme`
(the tonal spot dynamic scheme and its role mapping) in `ehviewer-theme`.

## Inputs

All inputs are pinned by SHA-256 in `export.py`; a missing or changed file fails
the lane.

| Artifact | Use |
| --- | --- |
| `material-kolor-android-4.1.1-sources.jar`, `material-color-utilities-android-4.1.1-sources.jar` (Maven Central) | The driver reads the entry point's parameters and defaults from them and requires the facts the port relies on: default spec version, platform and contrast level |
| `material-kolor-android-4.1.1.aar`, `material-color-utilities-android-4.1.1.aar` (Maven Central) | The compiled classes the oracle calls |
| Material 3 1.5.0-alpha19, UI graphics, runtime, runtime-annotation, unit, geometry, util and animation-core 1.12.0-alpha02 (Google Maven), collection-jvm 1.5.0, kotlin-stdlib 2.4.0 | The classes the compiled entry point links against: `ColorScheme`, `Color`, color spaces, snapshot state, springs |

`export.py` reads each file from the Gradle cache when it is there, else from
`build/materialkolor/`. `--fetch` downloads a missing pinned file and keeps it
only when its hash matches; CI runs it, so the lane needs no Gradle cache.

## Oracle

`MaterialKolorOracle.java` is compiled against the `classes.jar` of those AARs
and run on the host JDK (`JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64`). It
calls the compiled public entry point `DynamicColorSchemeKt.dynamicColorScheme-*$default`
(the non-composable overload taking `primary`) through reflection, because the
function and the `ColorScheme` getters have mangled names, passing the primary
color, `isDark`, `isAmoled` and the optional secondary and tertiary colors. The
synthetic `$default` method takes the mask of the parameters left at their
defaults; the driver derives it from the pinned sources, so style, contrast
level, spec version and platform are the library's. Nothing of the library is
restated: the oracle reads the 48 roles back through `ColorScheme`'s getters and
`Color.toArgb`. The lower layers are called directly: `Hct.Companion.fromInt` and
`from`, `TonalPalette.Companion.fromInt` and `fromHueAndChroma`, the default
`ViewingConditions`, and the solver's constant tables by reflection.

`export.py` writes `crates/ehviewer-theme/test_data/materialkolor-cases.tsv`:
tab-separated records, doubles as raw IEEE bits in 16 hex digits, colors as eight
hex digits (palette and scheme colors as the six digits of their opaque colors).

| Record | Columns after the kind |
| --- | --- |
| `#` | the generator and the JDK feature version |
| `roles` | the 48 role names, comma-separated, in the order of the scheme records |
| `viewing_conditions` | `n aw nbb ncb c nc rgbD0 rgbD1 rgbD2 fl flRoot z` of the default conditions |
| `table` | name, comma-separated doubles: `critical_planes` and the two solver matrices |
| `hct` | ARGB, then `hue chroma tone` of `Hct.fromInt` |
| `solve` | `hue chroma tone`, then the ARGB of `Hct.from(hue, chroma, tone)` |
| `palette` | `hue,chroma`, then the colors of tones 0 to 100 of `TonalPalette.fromHueAndChroma` |
| `palette_argb` | ARGB, then the colors of tones 0 to 100 of `TonalPalette.fromInt` |
| `scheme` | primary, secondary or `-`, tertiary or `-`, dark (0 or 1), AMOLED (0 or 1), then the 48 role colors |

About 3,060 records. `hct`: every fifth gray, the 6x6x6 cube and the scheme
primaries. `solve`: hues from -400 to 100000 degrees, chroma 0 to 300 (including
unreachable chroma, which takes the bisection path) and tones 0, 0.00005 to 100,
with the thresholds 99.9999 and 99.99995. `scheme`: 70 primaries (the black and
white corners, grays, pure and low-chroma colors, hue sweeps at two saturations,
wallpaper-like colors and one with alpha 0x80), each with no, only the secondary,
only the tertiary and both optional colors, in the light and the dark scheme,
AMOLED on and off (a light scheme with AMOLED on equals the one with it off).

`crates/ehviewer-theme/src/hct/tests.rs` and `src/scheme/tests.rs` replay every
record: tables, tones, solved and palette colors and all 48 roles of every scheme
equal the compiled classes' exactly; hue and chroma are compared within 8 units in
the last place.

```sh
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/materialkolor/export.py --fetch --check
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/materialkolor/export.py --check   # offline
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B parity/materialkolor/export.py           # regenerate after review
```

`--check` regenerates the case file in a temporary directory and compares bytes.

## Not covered

- The file records the JDK's `Math.pow`, `sin` and `cos`, which are not
  correctly rounded and differ from the platform `libm` the Rust port uses in
  the last bits (about one case in five differs in a hue or chroma); the header
  names the JDK feature version, and `--check` fails on a different one.
  Android's runtime may differ from the JDK in the same way. No recorded color
  differs.
- The tonal palette key color, the other palette styles, contrast levels,
  the 2025 spec version, the watch platform, the neutral, neutral variant and error
  overrides and the `modifyColorScheme` hook are not called by the application
  and are not ported.
- `TonalPalette.tone(Int)` (which averages tones 98 and 100 for yellow hues at
  99) is not called by the scheme; the palette records use `getHct(tone)`.
