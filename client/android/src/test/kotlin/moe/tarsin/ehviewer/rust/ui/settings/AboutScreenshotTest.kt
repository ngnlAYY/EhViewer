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
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsKind

/** The about page and its dialogs in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class AboutScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "about")

  private fun page(snapshot: uniffi.ehviewer.SettingsSnapshot) =
    shots.settings(snapshot, SettingsKind.ABOUT, "About")

  private val release =
    SettingsDialog.Confirm(
      "New version available!",
      "1.15.0",
      "Faster gallery list.\nFixed a crash in the reader.",
      "Download",
      OtherButton(null, false),
    )

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTop() {
    page(Fixtures.about())
    shots.capture("compact_top")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupMonthly() {
    page(Fixtures.about(backup = true, ci = false, interval = 30))
    shots.capture("compact_backup_monthly")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expanded() {
    page(Fixtures.about())
    shots.capture("expanded")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedEnd() {
    page(Fixtures.about())
    shots.scrollTo(RowId.CHECK_FOR_UPDATES)
    shots.capture("expanded_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewVersion() {
    shots.show { SettingsDialogs(release, FakeSettingsPage(null), LABELS) }
    shots.capture("compact_new_version")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactChecking() {
    page(Fixtures.about(busy = true))
    shots.capture("compact_checking")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLatest() {
    page(Fixtures.with(Fixtures.about(), notice = "Already the latest version"))
    shots.capture("compact_latest")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCheckFailed() {
    page(Fixtures.with(Fixtures.about(), notice = "Update failed: Network unreachable"))
    shots.capture("compact_check_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCheckFound() {
    page(Fixtures.with(Fixtures.about(busy = true), release))
    shots.capture("compact_check_found")
  }
}
