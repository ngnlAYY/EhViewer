package moe.tarsin.ehviewer.rust.ui.login

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The WebView sign-in screen once the attempt began. The platform's WebView draws over the window,
 * outside Compose, and Robolectric draws no page, so the baselines show the window the page fills.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class WebViewSignInScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun render() {
    val session = FakeWebViewSession(webViewSnapshot(shown = true))
    composeRule.show { WebViewSignInScreen(session.view) }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAttemptBegun() {
    render()
    composeRule.capture("webviewsignin", "compact_attempt_begun")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedAttemptBegun() {
    render()
    composeRule.capture("webviewsignin", "expanded_attempt_begun")
  }
}
