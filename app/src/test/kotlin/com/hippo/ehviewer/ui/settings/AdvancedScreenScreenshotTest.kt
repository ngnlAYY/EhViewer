package com.hippo.ehviewer.ui.settings

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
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

private const val SCREENSHOTS = "src/test/screenshots/advanced"

/**
 * Screenshot gate for [AdvancedScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. `Settings` is the host
 * build's: each test writes the preferences the screen shows, and they are put back afterwards. The
 * log dump, the export and the import wait for a document the system picker returns, and the
 * favourites backup pages through the site, which no host test may reach, so those steps get their
 * baselines after the move, with fakes.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class AdvancedScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var saved = Prefs()

  /** The preferences the screen shows. */
  private data class Prefs(
    val parseErrorBody: Boolean = true,
    val crashLog: Boolean = true,
    val readCacheSize: Int = 640,
    val hardwareBitmapThreshold: Int = 16384,
    val preloadThumbs: Boolean = false,
    val animateItems: Boolean = true,
    val desktopSite: Boolean = true,
    val signedIn: Boolean = false,
  )

  @Before
  fun saveSettings() {
    saved =
      Prefs(
        Settings.saveParseErrorBody.value,
        Settings.saveCrashLog.value,
        Settings.readCacheSize.value,
        Settings.hardwareBitmapThreshold.value,
        Settings.preloadThumbAggressively.value,
        Settings.animateItems.value,
        Settings.desktopSite.value,
        Settings.hasSignedIn.value,
      )
  }

  @After fun restore() = runBlocking { write(saved) }

  private suspend fun write(prefs: Prefs) = Settings.withMutableSnapshot {
    it[Settings.saveParseErrorBody] = prefs.parseErrorBody
    it[Settings.saveCrashLog] = prefs.crashLog
    it[Settings.readCacheSize] = prefs.readCacheSize
    it[Settings.hardwareBitmapThreshold] = prefs.hardwareBitmapThreshold
    it[Settings.preloadThumbAggressively] = prefs.preloadThumbs
    it[Settings.animateItems] = prefs.animateItems
    it[Settings.desktopSite] = prefs.desktopSite
    it[Settings.hasSignedIn] = prefs.signedIn
  }

  private fun showScreen(prefs: Prefs = Prefs()) {
    runBlocking { write(prefs) }
    host.show { AdvancedScreen(EmptyDestinationsNavigator) }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedOut() {
    showScreen()
    host.capture("compact_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedInEnd() {
    showScreen(Prefs(signedIn = true))
    composeRule.onNodeWithText(text(R.string.open_by_default)).performScrollTo()
    host.capture("compact_signed_in_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactChangedSettings() {
    showScreen(
      Prefs(
        parseErrorBody = false,
        crashLog = false,
        readCacheSize = 2560,
        hardwareBitmapThreshold = 4096,
        preloadThumbs = true,
        animateItems = false,
        desktopSite = false,
      )
    )
    host.capture("compact_changed_settings")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLanguageMenu() {
    showScreen()
    composeRule.onNodeWithText(text(R.string.settings_advanced_app_language_title)).performClick()
    host.capture("compact_language_menu")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedIn() {
    showScreen(Prefs(signedIn = true))
    host.capture("expanded_signed_in")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedInEnd() {
    showScreen(Prefs(signedIn = true))
    composeRule.onNodeWithText(text(R.string.open_by_default)).performScrollTo()
    host.capture("expanded_signed_in_end")
  }
}
