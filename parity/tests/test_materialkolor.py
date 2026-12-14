"""Regressions for the materialkolor oracle driver, on synthetic source text only."""

import importlib.util
import unittest
from pathlib import Path

LANE = Path(__file__).resolve().parents[1] / "materialkolor/export.py"
spec = importlib.util.spec_from_file_location("materialkolor", LANE)
if spec is None or spec.loader is None:
    raise RuntimeError("Cannot load the materialkolor oracle driver")
driver = importlib.util.module_from_spec(spec)
spec.loader.exec_module(driver)

ENTRY_POINT = """
/** Another overload. */
public fun dynamicColorScheme(
    seedColor: Color,
    isDark: Boolean,
): ColorScheme = TODO()

/** The one the application calls. */
public fun dynamicColorScheme(
    primary: Color,
    isDark: Boolean,
    isAmoled: Boolean = false,
    secondary: Color? = null,
    tertiary: Color? = null,
    neutral: Color? = null,
    neutralVariant: Color? = null,
    error: Color? = null,
    style: PaletteStyle = PaletteStyle.TonalSpot,
    contrastLevel: Double = Contrast.Default.value,
    specVersion: ColorSpec.SpecVersion = ColorSpec.SpecVersion.Default,
    platform: DynamicScheme.Platform = DynamicScheme.Platform.Default,
    modifyColorScheme: ((ColorScheme) -> ColorScheme)? = null,
): ColorScheme =
    dynamicColorScheme()
"""
SOURCES = {
    driver.ENTRY_POINT: ENTRY_POINT,
    driver.CONTRAST: "Default(0.0),\nMedium(0.5),",
    driver.SPEC_VERSION: "public val Default: SpecVersion = SPEC_2021",
    driver.DYNAMIC_SCHEME: "public val Default: Platform = PHONE",
}


class MaterialKolorDriverTest(unittest.TestCase):
    def test_reads_every_parameter_of_the_entry_point(self):
        parameters = driver.entry_point_parameters(ENTRY_POINT)
        self.assertEqual(
            [name for name, _ in parameters],
            ["primary", "isDark", "isAmoled", "secondary", "tertiary", "neutral", "neutralVariant", "error",
             "style", "contrastLevel", "specVersion", "platform", "modifyColorScheme"],
        )
        self.assertEqual(dict(parameters)["modifyColorScheme"], "null")
        self.assertIsNone(dict(parameters)["isDark"])

    def test_the_mask_marks_the_omitted_parameters(self):
        self.assertEqual(driver.check_defaults(SOURCES), 0x1FE0)
        parameters = driver.entry_point_parameters(ENTRY_POINT)
        self.assertEqual(driver.default_mask(parameters, tuple(name for name, _ in parameters)), 0)

    def test_rejects_an_omitted_parameter_without_a_default(self):
        parameters = driver.entry_point_parameters(ENTRY_POINT)
        with self.assertRaises(driver.LaneError):
            driver.default_mask(parameters, ("primary", "isAmoled"))

    def test_rejects_a_call_with_an_unknown_parameter(self):
        parameters = driver.entry_point_parameters(ENTRY_POINT)
        with self.assertRaises(driver.LaneError):
            driver.default_mask(parameters, ("primary", "isDark", "seedColor"))

    def test_rejects_changed_defaults(self):
        for old, new in (
            ("style: PaletteStyle = PaletteStyle.TonalSpot", "style: PaletteStyle = PaletteStyle.Vibrant"),
            ("error: Color? = null", "error: Color? = Color.Red"),
            ("contrastLevel: Double = Contrast.Default.value", "contrastLevel: Double = 0.5"),
        ):
            with self.assertRaises(driver.LaneError):
                driver.check_defaults({**SOURCES, driver.ENTRY_POINT: ENTRY_POINT.replace(old, new)})

    def test_rejects_changed_default_values(self):
        for path, text in (
            (driver.SPEC_VERSION, "public val Default: SpecVersion = SPEC_2025"),
            (driver.DYNAMIC_SCHEME, "public val Default: Platform = WATCH"),
            (driver.CONTRAST, "Default(0.5),"),
        ):
            with self.assertRaises(driver.LaneError):
                driver.check_defaults({**SOURCES, path: text})

    def test_rejects_a_missing_entry_point(self):
        with self.assertRaises(driver.LaneError):
            driver.entry_point_parameters("public fun other(primary: Color): ColorScheme")

    def test_rejects_an_unreadable_parameter(self):
        broken = ENTRY_POINT.replace("isDark: Boolean,\n    isAmoled", "isDark Boolean,\n    isAmoled")
        with self.assertRaises(driver.LaneError):
            driver.entry_point_parameters(broken)

    def test_pinned_artifacts_are_distinct_and_hashed(self):
        names = [artifact.name for artifact in driver.ARTIFACTS]
        self.assertEqual(len(names), len(set(names)))
        for artifact in driver.ARTIFACTS:
            self.assertRegex(artifact.sha256, "^[0-9a-f]{64}$")
            self.assertTrue(artifact.url.startswith("https://"))

    def test_pinned_artifacts_fail_closed_without_fetch(self):
        with self.assertRaises(driver.LaneError):
            driver.generate(Path("/nonexistent/work"), Path("/nonexistent/cache"), False)


if __name__ == "__main__":
    unittest.main()
