package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.OtherButton
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsKind

/** The privacy page and its dialog in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class PrivacyScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "privacy")

  private fun page(snapshot: uniffi.ehviewer.SettingsSnapshot) =
    shots.settings(snapshot, SettingsKind.PRIVACY, "Privacy")

  private fun clearConfirmation() =
    SettingsDialog.Confirm("Clear search history?", null, "", "Clear all", OtherButton(null, false))

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockOff() {
    page(Fixtures.privacy())
    shots.capture("compact_lock_off")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockImmediately() {
    page(Fixtures.privacy(Fixtures.privacyImmediateRows))
    shots.capture("compact_lock_immediately")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLockDelay() {
    page(Fixtures.privacy(Fixtures.privacyDelayRows))
    shots.capture("compact_lock_delay")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedLockDelay() {
    page(Fixtures.privacy(Fixtures.privacyDelayRows))
    shots.capture("expanded_lock_delay")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClearConfirmation() {
    page(Fixtures.with(Fixtures.privacy(), clearConfirmation()))
    shots.capture("compact_clear_confirmation")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCleared() {
    page(Fixtures.with(Fixtures.privacy(), notice = "Search history cleared"))
    shots.capture("compact_cleared")
  }
}
