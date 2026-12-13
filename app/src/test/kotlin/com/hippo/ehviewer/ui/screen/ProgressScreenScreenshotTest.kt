package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/progress"

/**
 * Screenshot and interaction gate for [ProgressScreen] (ADR 0009: render-only refactors keep pixels
 * and interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. The original screen asks
 * `EhEngine` for the token whenever its arguments are valid, which no host test can answer, so only
 * the invalid arguments render there: each of the three checks, and a click on the error, which
 * checks them again.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class ProgressScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val rules: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidGid() {
    showScreen(gid = -1L, token = TOKEN, page = PAGE)
    host.capture("compact_invalid_gid")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidToken() {
    showScreen(gid = GID, token = "invalid", page = PAGE)
    host.capture("compact_invalid_token")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidPage() {
    showScreen(gid = GID, token = TOKEN, page = -1)
    host.capture("compact_invalid_page")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidRetried() {
    showScreen(gid = -1L, token = TOKEN, page = PAGE)
    composeRule.onNodeWithText(string(R.string.error_something_wrong_happened)).performClick()
    host.capture("compact_invalid_retried")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedInvalidGid() {
    showScreen(gid = -1L, token = TOKEN, page = PAGE)
    host.capture("expanded_invalid_gid")
  }

  private fun showScreen(gid: Long, token: String, page: Int) = host.show {
    ProgressScreen(gid, token, page, EmptyDestinationsNavigator)
  }

  private fun string(id: Int) = composeRule.activity.getString(id)

  private companion object {
    const val GID = 2_000_000L
    const val TOKEN = "0123456789"
    const val PAGE = 3
  }
}
