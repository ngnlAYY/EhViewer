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
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.Screen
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

private const val SCREENSHOTS = "src/test/screenshots/avatar"

/**
 * Screenshot gate for [AvatarIcon], the account button of the gallery list's and favourites' bars
 * (ADR 0009: render-only refactors keep pixels and interactions), rendered by [ScreenshotHost] at
 * the end of a bar-wide row.
 *
 * The baselines were recorded before the image limits moved to Rust. `Settings` is the host
 * build's: each test writes whether the account is signed in and clears its avatar, which would
 * load from the site, and they are put back afterwards. A signed-in click loads the image limits
 * from the site and the guest dialog's button signs out, which no host test may do, so those steps
 * get their baselines after the move, with fakes.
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

  @Before
  fun saveSettings() {
    saved = Settings.hasSignedIn.value to Settings.avatar.value
  }

  @After fun restore() = runBlocking { write(saved.first, saved.second) }

  private suspend fun write(signedIn: Boolean, avatar: String?) = Settings.withMutableSnapshot {
    it[Settings.hasSignedIn] = signedIn
    it[Settings.avatar] = avatar
  }

  private fun showIcon(signedIn: Boolean) {
    runBlocking { write(signedIn, null) }
    host.show {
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

  private companion object {
    const val TIMEOUT = 5_000L
  }
}
