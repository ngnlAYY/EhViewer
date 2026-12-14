"""Regressions for the Material 3 color exporter, on synthetic sources only."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "material3_colors", WORKSPACE / "material3-colors/export.py"
)
if spec is None or spec.loader is None:
    raise RuntimeError("Cannot load the Material 3 color exporter")
exporter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(exporter)

PALETTE = """internal object PaletteTokens {
    val Neutral0 = Color(red = 0, green = 0, blue = 0)
    val Primary40 = Color(red = 103, green = 80, blue = 164)
    val Primary30 = Color(red = 79, green = 55, blue = 139)
}
"""
LIGHT_TOKENS = """internal object ColorLightTokens {
    val Primary = PaletteTokens.Primary40
    val Scrim = PaletteTokens.Neutral0
    val SurfaceTint = Primary
}
"""
SCHEME = """class ColorScheme(
    val primary: Color,
    val surfaceTint: Color,
    val scrim: Color,
) {
}

fun lightColorScheme(
    primary: Color = ColorLightTokens.Primary,
    scrim: Color = ColorLightTokens.Scrim,
    surfaceTint: Color = primary,
): ColorScheme =
    ColorScheme()

fun lightColorScheme(
    primary: Color = ColorLightTokens.Primary,
): ColorScheme =
    ColorScheme()

fun expressiveLightColorScheme() =
    lightColorScheme(
        // A comment the exporter ignores.
        primary = PaletteTokens.Primary30,
    )
"""
DYNAMIC = """internal fun dynamicLightColorScheme34(context: Context) =
    lightColorScheme(
        primary = ColorResourceHelper.getColor(context, android.R.color.system_primary_light),
        surfaceTint =
            ColorResourceHelper.getColor(
                context,
                android.R.color.system_primary_light,
            ),
        // scrim
    )
"""
TONAL = """@RequiresApi(31)
internal fun dynamicTonalPalette(context: Context): TonalPalette =
    TonalPalette(
        // The neutral tonal range, "neutral 2", from the generated palette.
        neutral100 = ColorResourceHelper.getColor(context, android.R.color.system_neutral1_0),
        neutral98 =
            ColorResourceHelper.getColor(context, android.R.color.system_neutral1_600)
                .setLuminance(98f),
        neutral4 =
            ColorResourceHelper.getColor(context, android.R.color.system_neutral1_600)
                .setLuminance(4.5f),
        primary40 = ColorResourceHelper.getColor(context, android.R.color.system_accent1_600),
    )

@RequiresApi(31)
internal fun dynamicLightColorScheme31(tonalPalette: TonalPalette) =
    lightColorScheme(
        primary = tonalPalette.primary40,
        surface = tonalPalette.neutral98,
        surfaceTint = tonalPalette.primary40,
    )
"""
THEME = """fun ColorScheme.amoled(amoled: Boolean) = if (amoled) {
    copy(
        surface = Color.Black,
        onSurface = Color.White,
    )
} else {
    this
}

@Composable
fun Color.scrim() = copy(alpha = if (isSystemInDarkTheme()) 0.5f else 0.9f)
"""
JAVAP_PALETTE = """  static {};
    Code:
         0: new           #2                  // class androidx/compose/material3/tokens/PaletteTokens
         3: dup
         4: invokespecial #378                // Method "<init>":()V
         7: putstatic     #381                // Field INSTANCE:Landroidx/compose/material3/tokens/PaletteTokens;
        10: bipush        103
        12: bipush        80
        14: sipush        164
        17: iconst_0
        18: bipush        8
        20: aconst_null
        21: invokestatic  #387                // Method androidx/compose/ui/graphics/ColorKt.Color$default:(IIIIILjava/lang/Object;)J
        24: putstatic     #16                 // Field Primary40:J
        27: return
}
"""
JAVAP_LIGHT = """  static {};
    Code:
        10: getstatic     #214                // Field androidx/compose/material3/tokens/PaletteTokens.INSTANCE:Landroidx/compose/material3/tokens/PaletteTokens;
        13: invokevirtual #217                // Method androidx/compose/material3/tokens/PaletteTokens."getPrimary40-0d7_KjU":()J
        16: putstatic     #16                 // Field Primary:J
       388: getstatic     #209                // Field INSTANCE:Landroidx/compose/material3/tokens/ColorLightTokens;
       391: pop
       392: getstatic     #116                // Field Primary:J
       395: putstatic     #184                // Field SurfaceTint:J
       398: return
}
"""


class Material3ColorsTest(unittest.TestCase):
    def test_reads_palette_and_role_tokens(self):
        self.assertEqual(
            exporter.palette(PALETTE)["Primary40"], (103, 80, 164)
        )
        self.assertEqual(
            exporter.role_tokens(LIGHT_TOKENS, "ColorLightTokens"),
            {
                "Primary": ("palette", "Primary40"),
                "Scrim": ("palette", "Neutral0"),
                "SurfaceTint": ("alias", "Primary"),
            },
        )
        for broken in (
            PALETTE.replace("blue = 0)", "blue = 0, alpha = 1)"),
            PALETTE.replace("blue = 164", "blue = 300"),
            PALETTE.replace("internal object", "object"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.palette(broken)
        for broken in (
            LIGHT_TOKENS.replace("    val Scrim", "    val Primary = PaletteTokens.Neutral0\n    val Scrim"),
            LIGHT_TOKENS.replace("= Primary\n", "= Color.Red\n"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.role_tokens(broken, "ColorLightTokens")

    def test_selects_the_overload_with_every_role(self):
        roles = exporter.constructor_roles(SCHEME)
        self.assertEqual(roles, ["primary", "surfaceTint", "scrim"])
        defaults = exporter.builder_defaults(SCHEME, "lightColorScheme", roles)
        self.assertEqual(defaults["surfaceTint"], "primary")
        with self.assertRaises(exporter.SourceError):
            exporter.builder_defaults(SCHEME, "lightColorScheme", roles + ["outline"])
        with self.assertRaises(exporter.SourceError):
            exporter.constructor_roles(SCHEME.replace("val scrim: Color,", "val scrim: Int,"))

    def test_resolves_defaults_overrides_and_parameter_references(self):
        roles = ["primary", "surfaceTint", "scrim"]
        defaults = exporter.builder_defaults(SCHEME, "lightColorScheme", roles)
        tokens = {"ColorLightTokens": exporter.role_tokens(LIGHT_TOKENS, "ColorLightTokens")}
        colors = exporter.palette(PALETTE)
        overrides = exporter.call_arguments(
            SCHEME, "fun expressiveLightColorScheme()", "lightColorScheme"
        )
        self.assertEqual(overrides, {"primary": "PaletteTokens.Primary30"})
        resolved = exporter.resolve(roles, defaults, overrides, tokens, colors)
        self.assertEqual(resolved["surfaceTint"], ((79, 55, 139), "Primary30"))
        self.assertEqual(resolved["scrim"], ((0, 0, 0), "Neutral0"))
        for broken in ({"primary": "Theme.Primary"}, {"primary": "PaletteTokens.Missing"}):
            with self.assertRaises(exporter.SourceError):
                exporter.resolve(roles, defaults, broken, tokens, colors)

    def test_reads_system_color_resources(self):
        roles = ["primary", "surfaceTint", "scrim"]
        self.assertEqual(
            exporter.system_reads(DYNAMIC, "dynamicLightColorScheme34", "lightColorScheme", roles),
            {"primary": "system_primary_light", "surfaceTint": "system_primary_light"},
        )
        for broken in (
            DYNAMIC.replace("surfaceTint =", "outline ="),
            DYNAMIC.replace("android.R.color.system_primary_light)", "Color.Red)"),
            DYNAMIC.replace("surfaceTint =", "primary ="),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.system_reads(broken, "dynamicLightColorScheme34", "lightColorScheme", roles)

    def test_reads_the_tonal_palette(self):
        self.assertEqual(
            exporter.tonal_palette(TONAL),
            [
                ("neutral100", "system_neutral1_0", None),
                ("neutral98", "system_neutral1_600", "98.0"),
                ("neutral4", "system_neutral1_600", "4.5"),
                ("primary40", "system_accent1_600", None),
            ],
        )
        for broken in (
            TONAL.replace(".setLuminance(98f)", ".setLuminance(98)"),
            TONAL.replace("android.R.color.system_accent1_600", "Color.Red"),
            TONAL.replace("primary40 =", "primary40 = 1,\n        neutral4 ="),
            TONAL.replace("TonalPalette(\n", "TonalPalette(\n        ", 1).replace("    )\n\n@Requires", ")\n\n@Requires"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.tonal_palette(broken)

    def test_reads_the_palette_key_of_each_role(self):
        roles = ["primary", "surface", "surfaceTint", "scrim"]
        keys = ["neutral100", "neutral98", "neutral4", "primary40"]
        self.assertEqual(
            exporter.palette_reads(TONAL, "dynamicLightColorScheme31", "lightColorScheme", roles, keys),
            {"primary": "primary40", "surface": "neutral98", "surfaceTint": "primary40"},
        )
        for broken in (
            TONAL.replace("tonalPalette.neutral98", "tonalPalette.neutral50"),
            TONAL.replace("surface = tonalPalette", "outline = tonalPalette"),
            TONAL.replace("tonalPalette.primary40,\n        surface", "Color.Red,\n        surface"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.palette_reads(broken, "dynamicLightColorScheme31", "lightColorScheme", roles, keys)

    def test_reads_the_original_amoled_and_scrim(self):
        self.assertEqual(
            exporter.amoled_and_scrim(THEME),
            ([("surface", "Black"), ("onSurface", "White")], "0.5", "0.9"),
        )
        for broken in (
            THEME.replace("Color.White", "Color.Gray"),
            THEME.replace("0.9f", "0.8"),
            THEME.replace("    this\n", "    copy()\n"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.amoled_and_scrim(broken)

    def test_requires_the_reproduced_compose_color_math(self):
        text = "\n".join(exporter.COMPOSE_COLOR_FACTS) + (
            "\n@Stable val Black = Color(0xFF000000)\n@Stable val White = Color(0xFFFFFFFF)\n"
        )
        self.assertEqual(
            exporter.compose_colors(text), {"Black": 0xFF000000, "White": 0xFFFFFFFF}
        )
        with self.assertRaises(exporter.SourceError):
            exporter.compose_colors(text.replace("+ 0.5f", "+ 0.4f"))
        with self.assertRaises(exporter.SourceError):
            exporter.compose_colors(text.replace("val White", "val Whitish"))

    def test_reads_compiled_token_objects(self):
        self.assertEqual(
            exporter.javap_tokens(JAVAP_PALETTE), {"Primary40": ("color", (103, 80, 164))}
        )
        self.assertEqual(
            exporter.javap_tokens(JAVAP_LIGHT),
            {"Primary": ("palette", "Primary40"), "SurfaceTint": ("alias", "Primary")},
        )
        for broken in (
            JAVAP_PALETTE.replace("bipush        8", "bipush        0"),
            JAVAP_PALETTE.replace("aconst_null", "ldc           #1"),
            JAVAP_PALETTE.replace("27: return", "27: nop"),
            JAVAP_PALETTE.replace("static {};", "static void f();"),
            JAVAP_LIGHT.replace("getPrimary40-0d7_KjU", "primary"),
            JAVAP_LIGHT.replace("391: pop\n", "391: pop\n       391: putstatic     #1 // Field Other:J\n"),
        ):
            with self.assertRaises(exporter.SourceError):
                exporter.javap_tokens(broken)

    def test_class_bytes_must_match_the_sources(self):
        colors = {"Primary40": (103, 80, 164)}
        tokens = {
            "ColorLightTokens": {"Primary": ("palette", "Primary40"), "SurfaceTint": ("alias", "Primary")},
            "ColorDarkTokens": {"Primary": ("palette", "Primary40"), "SurfaceTint": ("alias", "Primary")},
        }
        classes = {
            "PaletteTokens": JAVAP_PALETTE,
            "ColorLightTokens": JAVAP_LIGHT,
            "ColorDarkTokens": JAVAP_LIGHT,
        }
        exporter.cross_check(classes, colors, tokens)
        with self.assertRaises(exporter.SourceError):
            exporter.cross_check(classes, {"Primary40": (103, 80, 165)}, tokens)
        tokens["ColorDarkTokens"] = {"Primary": ("palette", "Primary80")}
        with self.assertRaises(exporter.SourceError):
            exporter.cross_check(classes, colors, tokens)

    def test_pinned_inputs_fail_closed(self):
        with self.assertRaises(exporter.SourceError):
            exporter.require_sha(b"changed", exporter.THEME_SHA256, "Theme.kt")
        with self.assertRaises(exporter.SourceError):
            exporter.generate(b"changed", b"", b"", {})
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            cached = root / "cache" / exporter.MATERIAL3_AAR.gradle_path
            self.assertEqual(
                exporter.artifact_path(exporter.MATERIAL3_AAR, root / "work", root / "cache"),
                root / "work" / exporter.MATERIAL3_AAR.name,
            )
            cached.parent.mkdir(parents=True)
            cached.write_bytes(b"aar")
            self.assertEqual(
                exporter.artifact_path(exporter.MATERIAL3_AAR, root / "work", root / "cache"),
                cached,
            )
            # An artifact that is already present is never downloaded again.
            exporter.fetch(exporter.MATERIAL3_AAR, cached)

    def test_rust_names(self):
        self.assertEqual(exporter.variant("system_on_primary_fixed_variant"), "OnPrimaryFixedVariant")
        self.assertEqual(exporter.variant("system_neutral1_600"), "Neutral1Shade600")
        self.assertEqual(exporter.variant("system_accent3_0"), "Accent3Shade0")
        self.assertEqual(exporter.camel("onPrimary"), "OnPrimary")
        self.assertEqual(exporter.hexadecimal(exporter.argb((103, 80, 164))), "0xFF67_50A4")


if __name__ == "__main__":
    unittest.main()
