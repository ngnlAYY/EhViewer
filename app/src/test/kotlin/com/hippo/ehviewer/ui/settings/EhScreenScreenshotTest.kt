package com.hippo.ehviewer.ui.settings

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.work.Configuration
import androidx.work.WorkManager
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhCookieStore
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import io.ktor.http.Url
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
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
import splitties.init.appCtx

private const val SCREENSHOTS = "src/test/screenshots/eh"

/** 08:30:15, a news time with seconds, which the picker cannot show. */
private const val NEWS_TIME = 8 * 3600 + 30 * 60 + 15

/**
 * Screenshot gate for [EhScreen] (ADR 0009: render-only refactors keep pixels and interactions),
 * rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. `Settings` is the host
 * build's and the cookies are Robolectric's `CookieManager`: a signed-in test stores made-up
 * identity cookies and the preferences a sign-in leaves, and every preference a test or a sign-out
 * writes is put back afterwards, with the cookies removed. The tests without a capture check what
 * the cookies and preferences hold after a dialog.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class EhScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var restoreSettings: () -> Unit = {}

  @Before
  fun save() {
    // A change of the news switch or time schedules the daily check through WorkManager, which
    // App Startup initializes in the app.
    if (!WorkManager.isInitialized())
      WorkManager.initialize(appCtx, Configuration.Builder().build())
    val signedIn = Settings.hasSignedIn.value
    val needSignIn = Settings.needSignIn.value
    val displayName = Settings.displayName.value
    val avatar = Settings.avatar.value
    val favSlot = Settings.defaultFavSlot.value
    val requestNews = Settings.requestNews.value
    val newsTime = Settings.requestNewsTime
    restoreSettings = {
      Settings.hasSignedIn.value = signedIn
      Settings.needSignIn.value = needSignIn
      Settings.displayName.value = displayName
      Settings.avatar.value = avatar
      Settings.defaultFavSlot.value = favSlot
      Settings.requestNews.value = requestNews
      Settings.requestNewsTime = newsTime
    }
  }

  @After
  fun restore() {
    restoreSettings()
    runBlocking { EhCookieStore.removeAllCookies() }
  }

  /**
   * Stores made-up identity cookies, with [igneous] for ExHentai, as a response's `Set-Cookie`
   * headers would, and what a sign-in sets. The store keeps the `CookieManager` it was created
   * with, which an earlier test may have made, so the cookies go through the store.
   */
  private fun signIn(igneous: Boolean = true) {
    EhCookieStore.saveResponseCookies(
      Url("https://e-hentai.org/"),
      listOf(
        "ipb_member_id=1234567; Domain=.e-hentai.org; Path=/",
        "ipb_pass_hash=0123456789abcdef0123456789abcdef; Domain=.e-hentai.org; Path=/",
      ),
    )
    if (igneous) {
      EhCookieStore.saveResponseCookies(
        Url("https://exhentai.org/"),
        listOf("igneous=fedcba987; Domain=.exhentai.org; Path=/"),
      )
    }
    Settings.hasSignedIn.value = true
    Settings.displayName.value = "Tester"
  }

  private fun showScreen(favSlot: Int = -2, requestNews: Boolean = false) {
    Settings.defaultFavSlot.value = favSlot
    Settings.requestNews.value = requestNews
    Settings.requestNewsTime = NEWS_TIME
    host.show { EhScreen(EmptyDestinationsNavigator) }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  /** Taps the screen's row that shows [text], scrolling to it first. */
  private fun tap(text: String) {
    composeRule.onNodeWithText(text).performScrollTo().performClick()
    composeRule.waitForIdle()
  }

  /** Taps what shows [text] in the open dialog. */
  private fun tapInDialog(text: String) {
    composeRule.onNodeWithText(text).performClick()
    composeRule.waitForIdle()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedOut() {
    showScreen()
    host.capture("compact_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedIn() {
    signIn()
    showScreen()
    host.capture("compact_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedInEnd() {
    signIn()
    showScreen(requestNews = true)
    composeRule.onNodeWithText(text(R.string.settings_eh_hide_hv_events)).performScrollTo()
    host.capture("compact_signed_in_end")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedIn() {
    signIn()
    showScreen()
    host.capture("expanded_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignOutDialog() {
    signIn()
    showScreen()
    tap("Tester")
    host.capture("compact_sign_out_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignOutDialogWithoutIgneous() {
    signIn(igneous = false)
    showScreen()
    tap("Tester")
    host.capture("compact_sign_out_dialog_without_igneous")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedOutAfterConfirming() {
    signIn()
    showScreen()
    tap("Tester")
    tapInDialog(text(R.string.settings_eh_sign_out))
    host.capture("compact_signed_out")
    assertFalse(Settings.hasSignedIn.value)
    assertNull(Settings.displayName.value)
    assertFalse(EhCookieStore.hasSignedIn())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aClearedIgneousKeepsTheSession() {
    signIn()
    showScreen()
    tap("Tester")
    tapInDialog(text(R.string.settings_eh_clear_igneous))
    // Robolectric's CookieManager keeps an expired cookie with an empty value; a device drops it.
    assertTrue(EhCookieStore.getIdentityCookies().last().second.isNullOrEmpty())
    assertTrue(Settings.hasSignedIn.value)
    assertTrue(EhCookieStore.hasSignedIn())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotSignedIn() {
    signIn()
    showScreen()
    tap(text(R.string.default_favorites_collection))
    host.capture("compact_fav_slot_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotSignedOut() {
    showScreen(favSlot = -1)
    tap(text(R.string.default_favorites_collection))
    host.capture("compact_fav_slot_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotPicked() {
    signIn()
    showScreen()
    tap(text(R.string.default_favorites_collection))
    tapInDialog(Settings.favCat[3])
    host.capture("compact_fav_slot_picked")
    assertEquals(3, Settings.defaultFavSlot.value)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPickedLocalFavoritesStoresMinusOne() {
    showScreen()
    tap(text(R.string.default_favorites_collection))
    tapInDialog(text(R.string.local_favorites))
    assertEquals(-1, Settings.defaultFavSlot.value)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewsTimePicker() {
    signIn()
    showScreen(requestNews = true)
    tap(text(R.string.settings_eh_request_news_timepicker))
    host.capture("compact_news_time_picker")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aConfirmedNewsTimeDropsTheSeconds() {
    signIn()
    showScreen(requestNews = true)
    tap(text(R.string.settings_eh_request_news_timepicker))
    composeRule.onNodeWithText(text(android.R.string.ok)).performClick()
    composeRule.waitForIdle()
    assertEquals(8 * 3600 + 30 * 60, Settings.requestNewsTime)
  }
}
