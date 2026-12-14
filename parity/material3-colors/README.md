# Material 3 colors

Generates `crates/ehviewer-theme/src/color/data.rs`, the original theme's
colors, from the sources the original application built with:

- `androidx.compose.material3:material3-android:1.5.0-alpha19` and
  `androidx.compose.ui:ui-graphics-android:1.12.0-alpha02`, the versions its
  runtime graphs selected (`parity/fixtures/signin/resolved-dependencies.json`).
  Their published sources jars are pinned by SHA-256; the Material 3 jar is the
  one whose `TextFieldDefaults.kt` and `Button.kt` hashes the SignIn
  `material-source.json` already binds.
- The original `Theme.kt` from `ORIGINAL_COMMIT`, pinned by SHA-256, for
  `amoled()` and `scrim()`.

Generated: the 48 roles in `ColorScheme`'s constructor order;
`lightColorScheme()`, `darkColorScheme()` and `expressiveLightColorScheme()`
(builder defaults resolved, including `surfaceTint = primary`); the
`android.R.color` resources `dynamicLight/DarkColorScheme34` read per role
(roles they leave unset keep the baseline token, which the exporter requires
to be a token, not another role); the tonal palette `dynamicTonalPalette` builds
(per palette key, the `android.R.color` resource it reads and the L* `setLuminance`
moves it to) and the palette key each role of `dynamicLight/DarkColorScheme31`
takes (unset roles keep the baseline token); the colors `amoled()` copies; the
`scrim()` alphas. The exporter also requires the exact sRGB conversion of
Compose's `Color(red, green, blue, alpha)` and `copy()`, which
`Color::copy_alpha` reproduces.

Cross-check: `PaletteTokens`, `ColorLightTokens` and `ColorDarkTokens` are
disassembled with `javap` from the pinned AAR (the Gradle cache copy when
present) and must hold exactly the values parsed from the sources.

```sh
python3 -B parity/material3-colors/export.py --fetch --check   # download once, verify
python3 -B parity/material3-colors/export.py --check           # verify, offline
python3 -B parity/material3-colors/export.py                   # regenerate after review
```

`--fetch` is the lane's only network access; downloads land in
`build/material3-colors/` and are kept only when their hash matches. A changed
input fails closed; review it before changing a pinned hash. The CAM16 functions
`setLuminance` calls are covered by `parity/material3-cam`. Not covered: the
palette and role tables are parsed from sources and not compared with the class
bytes of `dynamicTonalPalette` and the 31 builders; the materialkolor
wallpaper scheme; the actual system color values of a device or of Robolectric.
