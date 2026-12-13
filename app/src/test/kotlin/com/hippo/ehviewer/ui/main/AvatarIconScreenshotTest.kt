package com.hippo.ehviewer.ui.main

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.screen.ImageLimitsWire
import com.hippo.ehviewer.client.parser.Funds
import com.hippo.ehviewer.client.parser.HomeParser
import com.hippo.ehviewer.client.parser.Limits
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import java.io.IOException
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/avatar"

/**
 * Screenshot gate for [AvatarIcon], the account button of the gallery list's and favourites' bars
 * (ADR 0009: render-only refactors keep pixels and interactions), rendered by [ScreenshotHost] at
 * the end of a bar-wide row.
 *
 * The first three baselines were recorded before the image limits moved to Rust and did not change
 * with the move. `Settings` is the host build's: each test writes whether the account is signed in
 * and clears its avatar, which would load from the site, and they are put back afterwards. The
 * image limits are [LocalImageLimits] with fake sources, which record each step instead of loading
 * from the site, resetting or signing out, and with Rust's answers from `image_limits_wire.tsv`; a
 * test holds a load open to show the dialog while it loads.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class AvatarIconScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var saved: Pair<Boolean, String?> = false to null

  private val steps = CopyOnWriteArrayList<String>()
  private val loads = ConcurrentLinkedQueue<CompletableDeferred<HomeParser.Result>>()
  private var failing: String? = null

  private fun step(name: String) {
    steps += name
    if (name == failing) throw IOException("$name failed")
  }

  private val sources =
    object : AccountSources {
      override suspend fun fetchLimits(): HomeParser.Result {
        step("fetch")
        return loads.poll()?.await() ?: counted()
      }

      override suspend fun resetLimits() = step("reset")

      override suspend fun signOut() = step("signOut")
    }

  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
  private val limits = ImageLimits(ImageLimitsWire::nativeCall, sources, scope)

  private fun counted(limits: Limits = Limits(120, 5_000, 40)) =
    HomeParser.Result(limits, Funds(1_200, 30))

  @Before
  fun saveSettings() {
    saved = Settings.hasSignedIn.value to Settings.avatar.value
  }

  @After
  fun restore() {
    scope.cancel()
    runBlocking { write(saved.first, saved.second) }
  }

  private suspend fun write(signedIn: Boolean, avatar: String?) = Settings.withMutableSnapshot {
    it[Settings.hasSignedIn] = signedIn
    it[Settings.avatar] = avatar
  }

  private fun showIcon(signedIn: Boolean) {
    runBlocking { write(signedIn, null) }
    host.show(LocalImageLimits provides limits) {
      Screen(EmptyDestinationsNavigator) {
        Row(
          modifier = Modifier.fillMaxWidth().padding(8.dp),
          horizontalArrangement = Arrangement.End,
        ) {
          AvatarIcon()
        }
      }
    }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  private fun awaitText(text: String) =
    composeRule.waitUntil(TIMEOUT) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

  private fun awaitSteps(vararg expected: String) =
    composeRule.waitUntil(TIMEOUT) { steps == expected.toList() }

  private fun clickIcon() = composeRule.onNode(hasClickAction()).performClick()

  /** Opens the dialog on a held load, then ends it with [end] and waits for [shown]. */
  private fun showAnswer(shown: String, end: CompletableDeferred<HomeParser.Result>.() -> Unit) {
    val pending = CompletableDeferred<HomeParser.Result>()
    loads += pending
    showIcon(signedIn = true)
    clickIcon()
    awaitText(text(R.string.please_wait))
    pending.end()
    awaitText(shown)
  }

  private fun showLoaded(loaded: HomeParser.Result) =
    showAnswer(text(R.string.current_funds)) { complete(loaded) }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGuest() {
    showIcon(signedIn = false)
    host.capture("compact_guest")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGuestDialog() {
    showIcon(signedIn = false)
    composeRule.onNode(hasClickAction()).performClick()
    awaitText(text(R.string.settings_eh_identity_cookies_guest))
    host.capture("compact_guest_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedIn() {
    showIcon(signedIn = true)
    host.capture("compact_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGuestSignInSignsOut() {
    showIcon(signedIn = false)
    clickIcon()
    composeRule.onNodeWithText(text(R.string.sign_in)).performClick()
    awaitSteps("signOut")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsLoading() {
    loads += CompletableDeferred()
    showIcon(signedIn = true)
    clickIcon()
    awaitText(text(R.string.please_wait))
    host.capture("compact_limits_loading")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsCounted() {
    showLoaded(counted())
    host.capture("compact_limits_counted")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsRestricted() {
    showLoaded(counted(Limits(0, -1, 0)))
    awaitText(text(R.string.image_limits_restricted))
    host.capture("compact_limits_restricted")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsNormal() {
    showLoaded(counted(Limits(0, 0, 0)))
    awaitText(text(R.string.image_limits_normal))
    host.capture("compact_limits_normal")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsFailed() {
    showAnswer("fetch failed") { completeExceptionally(IOException("fetch failed")) }
    host.capture("compact_limits_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLimitsReloading() {
    runBlocking {
      limits.refresh()
      withTimeout(TIMEOUT) { limits.answer.first { it.isSome() } }
    }
    loads += CompletableDeferred()
    showIcon(signedIn = true)
    clickIcon()
    awaitText(text(R.string.current_funds))
    host.capture("compact_limits_reloading")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactResetReloadsTheLimits() {
    showIcon(signedIn = true)
    clickIcon()
    val reset = composeRule.activity.getString(R.string.reset_cost, 40)
    awaitText(reset)
    composeRule.onNodeWithText(reset).performClick()
    awaitSteps("fetch", "reset", "fetch")
    awaitText(reset)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailedResetIsShown() {
    failing = "reset"
    showIcon(signedIn = true)
    clickIcon()
    val reset = composeRule.activity.getString(R.string.reset_cost, 40)
    awaitText(reset)
    composeRule.onNodeWithText(reset).performClick()
    awaitText("reset failed")
    awaitSteps("fetch", "reset")
  }

  private companion object {
    const val TIMEOUT = 5_000L
  }
}
