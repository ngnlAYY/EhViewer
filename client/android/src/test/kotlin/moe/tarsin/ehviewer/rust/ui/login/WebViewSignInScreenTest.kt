package moe.tarsin.ehviewer.rust.ui.login

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.LocalSnackbarFabPadding
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The WebView sign-in screen reports the window area the page fills. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class WebViewSignInScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val noSnackbar = mutableStateOf(0.dp)

  private fun show(session: FakeWebViewSession) {
    composeRule.setContent {
      EhTheme {
        CompositionLocalProvider(LocalSnackbarFabPadding provides noSnackbar) {
          WebViewSignInScreen(session.view)
        }
      }
    }
    composeRule.waitForIdle()
  }

  @Test
  fun theWholeWindowIsGivenToThePageInPixels() {
    val session = FakeWebViewSession()
    show(session)
    // 411 by 891 dp at xhdpi (2x).
    assertEquals(listOf(uniffi.ehviewer.PageArea(0, 0, 822, 1782)), session.areas.distinct())
  }

  @Test
  fun aPlatformWithoutAPageReportsNoArea() {
    val session = FakeWebViewSession(webViewSnapshot(available = false))
    show(session)
    assertTrue(session.areas.isEmpty())
  }

  @Test
  fun anEntryThatLeftTheStackReportsNoArea() {
    val session = FakeWebViewSession(null)
    show(session)
    assertTrue(session.areas.isEmpty())
  }
}
