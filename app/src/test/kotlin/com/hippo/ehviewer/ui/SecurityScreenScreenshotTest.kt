package com.hippo.ehviewer.ui

import android.app.Application
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.zIndex
import androidx.lifecycle.Lifecycle
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import java.time.Duration
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/security"

/**
 * Screenshot gate for [SecurityScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost] over a stand-in for the screen it hides, with the
 * `zIndex` `MainActivity` gives it.
 *
 * The baselines were recorded before the lock's state moved to Rust: with the lock enabled a new
 * lock covers the screen, and with it disabled the screen shows. `Settings` is read through the
 * host build of the Rust library, and each test writes the preferences it reads.
 *
 * Two tests added with the move compare against those baselines: a lock enabled while the app is
 * away closes when the app returns after longer than the delay, and stays open when it returns
 * sooner.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class SecurityScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocked() {
    showScreen(security = true)
    host.capture("compact_locked")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDisabled() {
    showScreen(security = false)
    host.capture("compact_disabled")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedLocked() {
    showScreen(security = true)
    host.capture("expanded_locked")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClosesWhenEnabledAndResumedAfterTheDelay() {
    showScreen(security = false)
    writeSettings(security = true, delayMinutes = 0)
    leaveAndReturnAfter(Duration.ofSeconds(1))
    host.capture("compact_locked")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactStaysOpenWhenResumedWithinTheDelay() {
    showScreen(security = false)
    writeSettings(security = true, delayMinutes = 1)
    leaveAndReturnAfter(Duration.ofSeconds(30))
    host.capture("compact_disabled")
  }

  private fun writeSettings(security: Boolean, delayMinutes: Int) {
    runBlocking {
      Settings.withMutableSnapshot {
        it[Settings.security] = security
        it[Settings.securityDelay] = delayMinutes
      }
    }
    composeRule.waitForIdle()
  }

  /** Pauses the activity, lets [away] pass and resumes it. */
  private fun leaveAndReturnAfter(away: Duration) {
    val scenario = composeRule.activityRule.scenario
    scenario.moveToState(Lifecycle.State.STARTED)
    shadowOf(Looper.getMainLooper()).idleFor(away)
    scenario.moveToState(Lifecycle.State.RESUMED)
    composeRule.waitForIdle()
  }

  private fun showScreen(security: Boolean) {
    writeSettings(security, delayMinutes = 0)
    host.show {
      Box(modifier = Modifier.fillMaxSize()) {
        Text(text = "Behind the lock", modifier = Modifier.align(Alignment.Center))
        SecurityScreen(onError = {}, modifier = Modifier.zIndex(1f))
      }
    }
  }
}
