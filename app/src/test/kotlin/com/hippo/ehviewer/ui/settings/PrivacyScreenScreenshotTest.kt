package com.hippo.ehviewer.ui.settings

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/privacy"

/**
 * Screenshot gate for [PrivacyScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. `Settings` and the search
 * history are the host build's: each test writes the preferences the screen reads, and the
 * preferences and the history are put back afterwards. The tests without a capture check what the
 * history holds after a dialog.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class PrivacyScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var saved = Triple(false, 0, false)

  @Before
  fun saveSettings() {
    saved =
      Triple(Settings.security.value, Settings.securityDelay.value, Settings.enabledSecurity.value)
  }

  @After
  fun restore() = runBlocking {
    writeSettings(saved.first, saved.second, saved.third)
    SearchHistory.clear()
  }

  private suspend fun writeSettings(security: Boolean, delayMinutes: Int, secure: Boolean) =
    Settings.withMutableSnapshot {
      it[Settings.security] = security
      it[Settings.securityDelay] = delayMinutes
      it[Settings.enabledSecurity] = secure
    }

  private fun showScreen(security: Boolean, delayMinutes: Int = 0, secure: Boolean = false) {
    runBlocking { writeSettings(security, delayMinutes, secure) }
    host.show { PrivacyScreen(EmptyDestinationsNavigator) }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  private fun recordSearches() = runBlocking {
    SearchHistory.record("alpha")
    SearchHistory.record("beta")
  }

  private fun searches() = runBlocking { SearchHistory.suggestions("", 10) }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockOff() {
    showScreen(security = false)
    host.capture("compact_lock_off")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockImmediately() {
    showScreen(security = true)
    host.capture("compact_lock_immediately")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockDelay() {
    showScreen(security = true, delayMinutes = 5, secure = true)
    host.capture("compact_lock_delay")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedLockDelay() {
    showScreen(security = true, delayMinutes = 5, secure = true)
    host.capture("expanded_lock_delay")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClearConfirmation() {
    showScreen(security = false)
    composeRule.onNodeWithText(text(R.string.clear_search_history)).performClick()
    host.capture("compact_clear_confirmation")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCleared() {
    recordSearches()
    showScreen(security = false)
    composeRule.onNodeWithText(text(R.string.clear_search_history)).performClick()
    composeRule.onNodeWithText(text(R.string.clear_all)).performClick()
    host.capture("compact_cleared")
    assertEquals(emptyList(), searches())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedClearKeepsTheHistory() {
    recordSearches()
    showScreen(security = false)
    composeRule.onNodeWithText(text(R.string.clear_search_history)).performClick()
    composeRule.onNodeWithText(text(android.R.string.cancel)).performClick()
    composeRule.waitForIdle()
    // Both may be recorded within one millisecond, which leaves their order open.
    assertEquals(listOf("alpha", "beta"), searches().sorted())
  }
}
