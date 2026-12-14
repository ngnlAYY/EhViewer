"""Regressions for the CAM16 oracle driver, on synthetic javap output only."""

import importlib.util
import unittest
from pathlib import Path

LANE = Path(__file__).resolve().parents[1] / "material3-cam/export.py"
spec = importlib.util.spec_from_file_location("material3_cam", LANE)
if spec is None or spec.loader is None:
    raise RuntimeError("Cannot load the CAM16 oracle driver")
driver = importlib.util.module_from_spec(spec)
spec.loader.exec_module(driver)

CAM = "androidx/compose/material3/internal/colorUtil"
JAVAP = f"""Compiled from "DynamicTonalPalette.android.kt"
public final class androidx.compose.material3.DynamicTonalPaletteKt {{
  public static final long setLuminance-DxMtmZc(long, float);
    Code:
       0: fload_2
       1: f2d
       2: ldc2_w        #144                // double 1.0E-4d
       5: dcmpg
      14: fload_2
      16: ldc2_w        #146                // double 99.9999d
      19: dcmpl
      28: ior
      32: getstatic     #152                // Field {CAM}/CamUtils.INSTANCE:L{CAM}/CamUtils;
      37: invokevirtual #156                // Method {CAM}/CamUtils.argbFromLstar:(D)I
      40: invokestatic  #162                // Method androidx/compose/ui/graphics/ColorKt.Color:(I)J
      44: getstatic     #168                // Field {CAM}/Cam.Companion:L{CAM}/Cam$Companion;
      48: invokestatic  #172                // Method androidx/compose/ui/graphics/ColorKt."toArgb-8_81llA":(J)I
      51: invokevirtual #178                // Method {CAM}/Cam$Companion.fromInt:(I)L{CAM}/Cam;
      55: getstatic     #168                // Field {CAM}/Cam.Companion:L{CAM}/Cam$Companion;
      59: invokevirtual #182                // Method {CAM}/Cam.getHue:()F
      63: invokevirtual #185                // Method {CAM}/Cam.getChroma:()F
      67: invokevirtual #189                // Method {CAM}/Cam$Companion.getInt:(FFF)I
      74: invokestatic  #162                // Method androidx/compose/ui/graphics/ColorKt.Color:(I)J
      77: lreturn

  static {{}};
}}
"""


class CamDriverTest(unittest.TestCase):
    def test_accepts_the_reviewed_call_sequence(self):
        driver.check_set_luminance(JAVAP)

    def test_rejects_any_change_of_the_compiled_function(self):
        for broken in (
            JAVAP.replace("Cam.getChroma", "Cam.getJ"),
            JAVAP.replace("99.9999d", "99.999d"),
            JAVAP.replace("1.0E-4d", "1.0E-3d"),
            JAVAP.replace("dcmpg", "dcmpl"),
            JAVAP.replace("ior", "iand"),
            JAVAP.replace("setLuminance-DxMtmZc", "setLuminance"),
            JAVAP.replace("      14: fload_2\n", "      14: fload_2\n      15: invokestatic #1 // Method X.y:()V\n"),
        ):
            with self.assertRaises(driver.LaneError):
                driver.check_set_luminance(broken)

    def test_pinned_artifacts_fail_closed_without_fetch(self):
        with self.assertRaises(driver.LaneError):
            driver.generate(Path("/nonexistent/work"), Path("/nonexistent/cache"), False)


if __name__ == "__main__":
    unittest.main()
