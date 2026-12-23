package moe.tarsin.ehviewer.rust.ui.login

import moe.tarsin.ehviewer.rust.ui.OriginalPair
import moe.tarsin.ehviewer.rust.ui.assertBandsIdentical
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The sign-in baselines compared pixel by pixel with the original application's `signin` and
 * `webviewsignin` ones, recorded on the same Android level, windows and density. The compact ones
 * are split into bands so a difference names the part that moved.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class SignInOriginalBaselineTest {
  private val pairs =
    listOf(
      OriginalPair("signin", "compact_initial"),
      OriginalPair("signin", "compact_username_error"),
      OriginalPair("signin", "compact_password_error"),
      OriginalPair("signin", "compact_sticky_errors"),
      OriginalPair("signin", "compact_password_hidden"),
      OriginalPair("signin", "compact_password_hidden_again"),
      OriginalPair("signin", "compact_password_visible"),
      OriginalPair("signin", "expanded_initial"),
      OriginalPair("signin", "expanded_sticky_errors"),
      OriginalPair("signin", "expanded_password_visible"),
      OriginalPair("webviewsignin", "compact_attempt_begun"),
      OriginalPair("webviewsignin", "expanded_attempt_begun"),
    )

  @Test
  fun everyBaselineMatchesTheOriginalsPixelForPixel() {
    assertBandsIdentical(pairs) { height, name ->
      if (name.startsWith("expanded")) {
        listOf("caption and form" to (0 until height))
      } else {
        listOf(
          "logo" to (0 until 300),
          "fields" to (300 until 660),
          "notice" to (660 until 1240),
          "buttons" to (1240 until height),
        )
      }
    }
  }
}
