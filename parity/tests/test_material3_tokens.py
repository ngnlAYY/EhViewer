"""Regressions for the Material 3 tokens exporter, on synthetic sources only."""

import importlib.util
import unittest
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "material3_tokens", WORKSPACE / "material3-tokens/export.py"
)
if spec is None or spec.loader is None:
    raise RuntimeError("Cannot load the Material 3 tokens exporter")
exporter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(exporter)

TYPEFACE = """internal object TypefaceTokens {
    val Brand = FontFamily.SansSerif
    val Plain = FontFamily.SansSerif
    val WeightBold = FontWeight.Bold
    val WeightMedium = FontWeight.Medium
    val WeightRegular = FontWeight.Normal
}
"""
SCALE = """internal object TypeScaleTokens {
    val BodyLargeFont = TypefaceTokens.Plain
    val BodyLargeLineHeight = 24.0.sp
    val BodyLargeSize = 16.sp
    val BodyLargeTracking = -0.5.sp
    val BodyLargeWeight = TypefaceTokens.WeightRegular
    // TODO a comment the exporter ignores
    val BodyLargeEmphasizedFont = TypefaceTokens.Plain
    val BodyLargeEmphasizedLineHeight = 24.0.sp
    val BodyLargeEmphasizedSize = 16.sp
    val BodyLargeEmphasizedTracking = 0.sp
    val BodyLargeEmphasizedWeight = TypefaceTokens.WeightMedium
}
"""
STYLE = """    val BodyLarge: TextStyle
        inline get() =
            DefaultTextStyle.copy(
                fontFamily = fontFamily ?: TypeScaleTokens.BodyLargeFont,
                fontWeight = TypeScaleTokens.BodyLargeWeight,
                fontSize = TypeScaleTokens.BodyLargeSize,
                lineHeight = TypeScaleTokens.BodyLargeLineHeight,
                letterSpacing = TypeScaleTokens.BodyLargeTracking,
            )
"""
TYPOGRAPHY_TOKENS = (
    "internal class TypographyTokens(val fontFamily: FontFamily? = null) {\n"
    + STYLE
    + "\n    // A comment.\n"
    + STYLE.replace("BodyLarge", "BodyLargeEmphasized")
    + """}

internal val DefaultLineHeightStyle =
    LineHeightStyle(alignment = LineHeightStyle.Alignment.Center, trim = LineHeightStyle.Trim.None)

internal val DefaultTextStyle =
    TextStyle.Default.copy(
        platformStyle = defaultPlatformTextStyle(),
        lineHeightStyle = DefaultLineHeightStyle,
    )
"""
)


def typography_source(emphasized: str = "bodyLarge") -> str:
    return f"""class Typography(
    val bodyLarge: TypographyStyle = typographyTokens.BodyLarge,
    bodyLargeEmphasized: TextStyle = typographyTokens.BodyLargeEmphasized,
) {{
    constructor(
        bodyLarge: TextStyle = typographyTokens.BodyLarge,
    ) : this(
        bodyLarge = bodyLarge,
        bodyLargeEmphasized = {emphasized},
    )
}}
internal val LocalTypography = staticCompositionLocalOf {{ Typography() }}
private val typographyTokens: TypographyTokens = TypographyTokens()
""".replace("TypographyStyle", "TextStyle")


SHAPE_TOKENS = """internal object ShapeTokens {
    val CornerExtraSmall = RoundedCornerShape(4.0.dp)
    val CornerExtraSmallTop =
        RoundedCornerShape(
            topStart = 4.0.dp,
            topEnd = 4.0.dp,
            bottomEnd = 0.0.dp,
            bottomStart = 0.0.dp,
        )
    val CornerFull = CircleShape
    val CornerNone = RectangleShape
    val CornerValueNone = CornerSize(0.0.dp)
}
"""
SHAPES = """@Immutable
class Shapes
@Material3ExpressiveApi
constructor(
    // Omitted: None and Full.
    val extraSmall: CornerBasedShape = ShapeDefaults.ExtraSmall,
    largeIncreased: CornerBasedShape = ShapeDefaults.LargeIncreased,
) {
}

object ShapeDefaults {
    /** Documentation. */
    val ExtraSmall: CornerBasedShape = ShapeTokens.CornerExtraSmall

    @get:Material3ExpressiveApi
    val LargeIncreased: CornerBasedShape = ShapeTokens.CornerLargeIncreased

    internal val CornerNone: CornerSize = ShapeTokens.CornerValueNone
}
internal val LocalShapes = staticCompositionLocalOf { Shapes() }
"""


def motion_tokens_source(name: str, changed: str | None = None) -> str:
    lines = []
    for key in exporter.SPEC_KEYS:
        for kind, value in (("Damping", "0.5f"), ("Stiffness", "100.0f")):
            lines.append(f"    val Spring{key}{kind} = {value}")
    if changed:
        lines[0] = changed
    return f"internal object {name} {{\n" + "\n".join(lines) + "\n}\n"


def implementation(name: str, tokens: str, broken: bool = False) -> str:
    parts = []
    for key in exporter.SPEC_KEYS:
        member = exporter.lower(key)
        parts.append(
            f"        private val {member}Spec =\n            spring<Any>(\n"
            f"                dampingRatio = {tokens}.Spring{key}Damping,\n"
            f"                stiffness = {tokens}.Spring{key}Stiffness,\n            )\n"
        )
    functions = [
        f"        override fun <T> {exporter.lower(key)}Spec(): FiniteAnimationSpec<T> {{\n"
        f"            return {exporter.lower(key)}Spec as FiniteAnimationSpec<T>\n        }}\n"
        for key in exporter.SPEC_KEYS
    ]
    body = "\n".join(parts + functions)
    if broken:
        body = body.replace("Spring", "Springs", 1)
    return f"    @Suppress(\"UNCHECKED_CAST\")\n    private object {name} : MotionScheme {{\n{body}    }}\n"


MOTION_TOKENS = """internal object MotionTokens {
    const val DurationShort1 = 50.0
    val EasingLinearCubicBezier = CubicBezierEasing(0.0f, 0.0f, 1.0f, 1.0f)
    val EasingEmphasizedAccelerateCubicBezier = CubicBezierEasing(0.3f, 0.0f, 0.8f, 0.15f)
}
"""
THEME = """    MaterialTheme(colorScheme = colors, motionScheme = CustomMotionScheme) {
    }
object CustomMotionScheme : MotionScheme by MotionScheme.expressive() {
    override fun <T> defaultSpatialSpec() = defaultEffectsSpec<T>()
}
"""
SCALE_CLINIT = """  static {};
    Code:
       0: ldc2_w        #1                  // double 0.5d
       3: invokestatic  #2                  // Method androidx/compose/ui/unit/TextUnitKt.getSp:(D)J
       4: lstore_0
       5: lload_0
       6: putstatic     #3                  // Field BodyLargeTracking:J
      10: lload_0
      11: invokestatic  #4                  // Method androidx/compose/ui/unit/TextUnit."getRawType-impl":(J)J
      14: lload_0
      15: invokestatic  #5                  // Method androidx/compose/ui/unit/TextUnit."getValue-impl":(J)F
      18: fneg
      19: invokestatic  #6                  // Method androidx/compose/ui/unit/TextUnitKt.pack:(JF)J
      22: putstatic     #7                  // Field Negated:J
      25: new           #8                  // class androidx/compose/ui/text/PlatformTextStyle
      28: dup
      29: iconst_0
      30: invokespecial #9                  // Method androidx/compose/ui/text/PlatformTextStyle."<init>":(Z)V
      33: putstatic     #10                 // Field Platform:Landroidx/compose/ui/text/PlatformTextStyle;
      36: return
"""


class TypographyTests(unittest.TestCase):
    def test_typefaces_and_scale(self) -> None:
        faces = exporter.typefaces(TYPEFACE)
        self.assertEqual(faces["WeightRegular"], ("weight", "Normal"))
        self.assertEqual(faces["Brand"], ("family", "SansSerif"))
        scale = exporter.type_scale(SCALE)
        self.assertEqual(scale["BodyLarge"]["Tracking"], -0.5)
        self.assertEqual(scale["BodyLargeEmphasized"]["Tracking"], 0.0)
        self.assertEqual(scale["BodyLarge"]["Weight"], "WeightRegular")

    def test_unsupported_typefaces_and_scale_fail_closed(self) -> None:
        with self.assertRaises(exporter.SourceError):
            exporter.typefaces(TYPEFACE.replace("FontFamily.SansSerif", "FontFamily.Serif", 1))
        with self.assertRaises(exporter.SourceError):
            exporter.typefaces(TYPEFACE.replace("    val Plain = FontFamily.SansSerif\n", ""))
        with self.assertRaises(exporter.SourceError):
            exporter.type_scale(SCALE.replace("16.sp", "16.dp"))
        with self.assertRaises(exporter.SourceError):
            exporter.type_scale(SCALE.replace("    val BodyLargeSize = 16.sp\n", ""))
        with self.assertRaises(exporter.SourceError):
            exporter.type_scale(SCALE.replace("TypefaceTokens.Plain", "Plain", 1))

    def test_typography_tokens_and_defaults(self) -> None:
        styles, line_height = exporter.typography_tokens(TYPOGRAPHY_TOKENS)
        self.assertEqual(styles, ["BodyLarge", "BodyLargeEmphasized"])
        self.assertEqual(line_height, ("Center", "None"))
        with self.assertRaises(exporter.SourceError):
            exporter.typography_tokens(TYPOGRAPHY_TOKENS.replace("TypeScaleTokens.BodyLargeSize", "TypeScaleTokens.BodyLargeSizes"))
        with self.assertRaises(exporter.SourceError):
            exporter.typography_tokens(TYPOGRAPHY_TOKENS.replace("Trim.None", "Trim.Everything"))
        with self.assertRaises(exporter.SourceError):
            exporter.typography_tokens(TYPOGRAPHY_TOKENS.replace("platformStyle = defaultPlatformTextStyle(),", ""))

    def test_platform_padding(self) -> None:
        text = (
            "private const val DefaultIncludeFontPadding = false\n"
            "PlatformTextStyle(includeFontPadding = DefaultIncludeFontPadding)\n"
            "internal actual fun defaultPlatformTextStyle(): PlatformTextStyle? = DefaultPlatformTextStyle\n"
        )
        self.assertFalse(exporter.platform_padding(text))
        self.assertTrue(exporter.platform_padding(text.replace("false", "true")))
        with self.assertRaises(exporter.SourceError):
            exporter.platform_padding(text.replace("DefaultPlatformTextStyle\n", "Other\n"))

    def test_emphasized_roles_default_to_the_plain_style(self) -> None:
        with self.assertRaisesRegex(exporter.SourceError, "roles changed"):
            exporter.typography_roles(typography_source())

    def test_typography_roles_with_thirty_parameters(self) -> None:
        plain = [f"role{index}" for index in range(15)]
        every = plain + [f"{role}Emphasized" for role in plain]
        header = "".join(
            f"    {'val ' if index < 15 else ''}{role}: TextStyle = typographyTokens.{exporter.variant(role)},\n"
            for index, role in enumerate(every)
        )
        defaults = "".join(
            f"        {role}: TextStyle = typographyTokens.{exporter.variant(role)},\n" for role in plain
        )

        def source(emphasized: str) -> str:
            arguments = "".join(f"        {role} = {role},\n" for role in plain)
            arguments += "".join(f"        {role}Emphasized = {emphasized(role)},\n" for role in plain)
            return (
                f"class Typography(\n{header}) {{\n    constructor(\n{defaults}    ) : this(\n{arguments}    )\n}}\n"
                "internal val LocalTypography = staticCompositionLocalOf { Typography() }\n"
                "private val typographyTokens: TypographyTokens = TypographyTokens()\n"
            )

        roles, assignment = exporter.typography_roles(source(lambda role: role))
        self.assertEqual(roles, every)
        self.assertEqual(assignment["role3Emphasized"], "role3")
        self.assertEqual(assignment["role3"], "role3")
        with self.assertRaisesRegex(exporter.SourceError, "15-parameter"):
            exporter.typography_roles(source(lambda role: "role0"))


class ShapeTests(unittest.TestCase):
    def test_shape_tokens(self) -> None:
        shapes, sizes = exporter.shape_tokens(SHAPE_TOKENS)
        self.assertEqual(shapes["CornerExtraSmall"], ("uniform", 4.0))
        self.assertEqual(shapes["CornerExtraSmallTop"], ("corners", 4.0, 4.0, 0.0, 0.0))
        self.assertEqual(shapes["CornerFull"], ("full",))
        self.assertEqual(shapes["CornerNone"], ("none",))
        self.assertEqual(sizes, {"CornerValueNone": 0.0})

    def test_unsupported_shape_tokens_fail_closed(self) -> None:
        with self.assertRaises(exporter.SourceError):
            exporter.shape_tokens(SHAPE_TOKENS.replace("topEnd = 4.0.dp,\n            bottomEnd = 0.0.dp,", "bottomEnd = 0.0.dp,\n            topEnd = 4.0.dp,"))
        with self.assertRaises(exporter.SourceError):
            exporter.shape_tokens(SHAPE_TOKENS.replace("CircleShape", "CutCornerShape(4.0.dp)"))
        with self.assertRaises(exporter.SourceError):
            exporter.shape_tokens(SHAPE_TOKENS.replace("4.0.dp)", "4.0.px)", 1))

    def test_shape_roles(self) -> None:
        tokens = {"CornerExtraSmall": ("uniform", 4.0), "CornerLargeIncreased": ("uniform", 20.0)}
        self.assertEqual(
            exporter.shape_roles(SHAPES, tokens),
            [("extraSmall", "CornerExtraSmall"), ("largeIncreased", "CornerLargeIncreased")],
        )
        with self.assertRaises(exporter.SourceError):
            exporter.shape_roles(SHAPES, tokens | {"CornerLargeIncreased": ("corners", 1.0, 1.0, 1.0, 1.0)})
        with self.assertRaises(exporter.SourceError):
            exporter.shape_roles(SHAPES.replace("ShapeDefaults.LargeIncreased", "ShapeDefaults.Other"), tokens)


class MotionTests(unittest.TestCase):
    def test_spring_tokens(self) -> None:
        values = exporter.spring_values(motion_tokens_source("StandardMotionTokens"), "StandardMotionTokens")
        self.assertEqual(len(values), 12)
        self.assertEqual(values["SpringFastSpatialDamping"], 0.5)
        with self.assertRaises(exporter.SourceError):
            exporter.spring_values(
                motion_tokens_source("StandardMotionTokens", "    val SpringDefaultSpatialDamping = 1"),
                "StandardMotionTokens",
            )
        with self.assertRaises(exporter.SourceError):
            exporter.spring_values(
                motion_tokens_source("StandardMotionTokens").replace("SpringSlowEffectsStiffness", "SpringSlowStiffness"),
                "StandardMotionTokens",
            )

    def test_motion_tokens(self) -> None:
        durations, easings = exporter.motion_tokens(MOTION_TOKENS)
        self.assertEqual(durations, {"DurationShort1": 50.0})
        self.assertEqual(easings["EasingEmphasizedAccelerateCubicBezier"], (0.3, 0.0, 0.8, 0.15))
        with self.assertRaises(exporter.SourceError):
            exporter.motion_tokens(MOTION_TOKENS.replace("0.8f, 0.15f", "0.8f"))
        with self.assertRaises(exporter.SourceError):
            exporter.motion_tokens(MOTION_TOKENS.replace("const val DurationShort1 = 50.0", "val Other = 1"))

    def test_motion_scheme_wiring(self) -> None:
        source = (
            implementation("StandardMotionSchemeImpl", "StandardMotionTokens")
            + implementation("ExpressiveMotionSchemeImpl", "ExpressiveMotionTokens")
            + "fun standard(): MotionScheme = StandardMotionSchemeImpl\n"
            + "fun expressive(): MotionScheme = ExpressiveMotionSchemeImpl\n"
        )
        exporter.motion_schemes(source)
        with self.assertRaises(exporter.SourceError):
            exporter.motion_schemes(source.replace("ExpressiveMotionTokens.SpringFastSpatialDamping", "StandardMotionTokens.SpringFastSpatialDamping"))
        with self.assertRaises(exporter.SourceError):
            exporter.motion_schemes(source.replace("fun expressive(): MotionScheme = ExpressiveMotionSchemeImpl", ""))
        broken = implementation("StandardMotionSchemeImpl", "StandardMotionTokens", broken=True)
        with self.assertRaises(exporter.SourceError):
            exporter.motion_scheme(broken, "StandardMotionSchemeImpl", "StandardMotionTokens")

    def test_the_app_theme(self) -> None:
        exporter.app_theme(THEME)
        with self.assertRaises(exporter.SourceError):
            exporter.app_theme(THEME.replace("colorScheme = colors,", "colorScheme = colors, typography = T,"))
        with self.assertRaises(exporter.SourceError):
            exporter.app_theme(THEME.replace("defaultEffectsSpec<T>()", "fastEffectsSpec<T>()"))


class ClassByteTests(unittest.TestCase):
    def test_evaluate_stores_constants_calls_and_objects(self) -> None:
        fields, _ = exporter.evaluate(SCALE_CLINIT)
        self.assertEqual(fields["BodyLargeTracking"], ("call", "TextUnitKt.getSp", 0.5))
        self.assertEqual(fields["Negated"], ("call", "TextUnitKt.getSp", -0.5))
        self.assertEqual(fields["Platform"], ("new", "PlatformTextStyle", 0))

    def test_unknown_instructions_fail_closed(self) -> None:
        with self.assertRaises(exporter.SourceError):
            exporter.evaluate("static {};\n    Code:\n       0: iadd\n")
        with self.assertRaises(exporter.SourceError):
            exporter.evaluate("static {};\n    Code:\n       0: iconst_0\n")
        with self.assertRaises(exporter.SourceError):
            exporter.negated_sp(
                ("call", "TextUnitKt.pack", ("call", "TextUnit.getRawType", ("x",)), ("neg", ("y",)))
            )

    def test_method_bodies_and_constants(self) -> None:
        output = "  a();\n    Code:\n       0: return\n\n  static {};\n    Code:\n       0: return\n"
        self.assertIn("static {};", exporter.method_body(output, "static {};"))
        self.assertNotIn("a();", exporter.method_body(output, "static {};"))
        with self.assertRaises(exporter.SourceError):
            exporter.method_body(output, "missing")
        constants = "  public static final double DurationShort1 = 50.0d;\n  static final int x = 1;\n"
        self.assertEqual(exporter.javap_constants(constants), {"DurationShort1": 50.0})


class GenerationTests(unittest.TestCase):
    def test_rust_literals_and_enums(self) -> None:
        self.assertEqual(exporter.literal(1600), "1600.0")
        self.assertEqual(exporter.literal(-0.2), "-0.2")
        lines = exporter.enum("Kind", "Doc.", [("A", "a", "Alpha."), ("B", "b", "Beta.")], "All.", "Name.")
        text = "\n".join(lines)
        self.assertIn("pub const ALL: [Self; 2]", text)
        self.assertIn('Self::B => "b",', text)

    def test_generated_text_starts_with_the_header(self) -> None:
        parsed = {
            "durations": {"DurationShort1": 50.0},
            "easings": {"EasingLinearCubicBezier": (0.0, 0.0, 1.0, 1.0)},
            "standard": exporter.spring_values(motion_tokens_source("StandardMotionTokens"), "StandardMotionTokens"),
            "expressive": exporter.spring_values(motion_tokens_source("ExpressiveMotionTokens"), "ExpressiveMotionTokens"),
        }
        text = exporter.motion_rust(parsed)
        self.assertTrue(text.startswith(exporter.HEADER + "\n"))
        self.assertIn("Linear,", text)
        self.assertIn("default_spatial: Spring {", text)

    def test_drifted_inputs_are_rejected(self) -> None:
        with self.assertRaisesRegex(exporter.SourceError, "drifted"):
            exporter.generate(b"not the pinned jar", b"", None)


if __name__ == "__main__":
    unittest.main()
