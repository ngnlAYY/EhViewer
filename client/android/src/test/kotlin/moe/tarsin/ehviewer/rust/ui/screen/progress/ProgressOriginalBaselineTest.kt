package moe.tarsin.ehviewer.rust.ui.screen.progress

import moe.tarsin.ehviewer.rust.ui.OriginalPair
import moe.tarsin.ehviewer.rust.ui.assertPixelIdentical
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The baselines of the progress screen next to the original application's Roborazzi baselines of
 * the directory `progress`, recorded on the same Android level, windows and density.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class ProgressOriginalBaselineTest {
  @Test
  fun everyBaselineMatchesTheOriginalsPixelForPixel() {
    assertPixelIdentical(
      listOf(
          "compact_invalid_gid",
          "compact_invalid_token",
          "compact_invalid_page",
          "compact_invalid_retried",
          "expanded_invalid_gid",
          "compact_loading",
          "compact_failed",
          "compact_failed_retried",
          "expanded_failed",
        )
        .map { OriginalPair("progress", it) }
    )
  }
}
