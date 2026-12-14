# Material 3 tokens

Generates `crates/ehviewer-theme/src/{typography,shape,motion}/data.rs`, the
original theme's typography, shapes and motion. The original `MaterialTheme`
set only `colorScheme` and `motionScheme = CustomMotionScheme` (`Theme.kt` at
`ORIGINAL_COMMIT`, pinned by SHA-256 through the material3-colors lane), so it
used Material 3's default `Typography()` and `Shapes()` and a motion scheme
that is `MotionScheme.expressive()` except that `defaultSpatialSpec` returns
`defaultEffectsSpec`.

Inputs are the material3-colors lane's pinned artifacts, imported from
`parity/material3-colors/export.py` with its cache and download helpers:
`material3-android-1.5.0-alpha19-sources.jar` (SHA-256 `150c4fc4...f31058`) and,
for the cross-check, `material3-android-1.5.0-alpha19.aar` (SHA-256
`d77c3f8e...e34f4`, the Gradle cache copy when present).

Generated: every `Typography` constructor role in order (30) with the style
`Typography()` assigns it, the shared line-height style and font-padding facts;
every `Shapes` constructor role (8) with the `ShapeTokens` corner its default is,
all 15 corner shape tokens (uniform, per-corner, full, none) and the 9 corner
size tokens; the standard and expressive spring schemes (which token feeds each
spec is parsed from `MotionScheme.kt`), the 16 duration tokens and the 10
cubic-bezier easing tokens. `MotionScheme::app()` in the crate applies the one
override the original made.

`Typography()` resolves to the 15-parameter constructor, which assigns each
emphasized role its plain role's style; the 30-parameter constructor's
emphasized tokens (medium and bold weights) are not what the application used.
The exporter requires that constructor shape in the sources and, with the AAR,
that `LocalTypography`'s initializer calls it.

Cross-check (AAR cached or `--fetch`ed): the static initializers of
`TypefaceTokens`, `TypeScaleTokens`, `ShapeTokens`, `StandardMotionTokens`,
`ExpressiveMotionTokens` and `MotionTokens`, `DefaultLineHeightStyle` and
`DefaultTextStyle` in `TypographyTokensKt`, `defaultPlatformTextStyle` and
`LocalTypography`'s lambda are disassembled with `javap`, evaluated by a small
stack interpreter and must equal the values parsed from the sources. Without
the AAR the exporter prints that the class bytes were not cross-checked.

Not cross-checked (their sources, `androidx.compose.ui:ui-text` and
`ui-unit`, are not pinned): the numbers behind `FontWeight.Normal`, `Medium`
and `Bold` (400, 500, 700), `FontFamily.SansSerif` as the platform sans-serif
family, the meaning of `LineHeightStyle.Alignment.Center` and `Trim.None`,
`TextStyle.Default`'s own values, and the spring's null visibility threshold
(`spring<Any>(dampingRatio, stiffness)` passes none). Which components use
which token is not generated.

```sh
python3 -B parity/material3-tokens/export.py --fetch --check   # download once, verify
python3 -B parity/material3-tokens/export.py --check           # verify, offline
python3 -B parity/material3-tokens/export.py                   # regenerate after review
```

`--fetch` is the lane's only network access and shares `build/material3-colors/`.
A changed input fails closed; review it before changing a pinned hash.
