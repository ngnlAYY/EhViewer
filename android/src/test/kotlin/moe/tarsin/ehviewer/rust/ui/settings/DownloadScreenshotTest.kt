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

/** The download page and its dialogs in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class DownloadScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "download")

  private fun page(snapshot: uniffi.ehviewer.SettingsSnapshot) =
    shots.settings(snapshot, SettingsKind.DOWNLOAD, "Download")

  private fun warning() =
    SettingsDialog.Confirm(
      "Warning",
      null,
      "The default download directory is not empty!",
      "Pick a new location",
      OtherButton("Reset to default", true),
    )

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTop() {
    page(Fixtures.download())
    shots.capture("compact_top")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactChangedSettings() {
    page(Fixtures.download(changed = true))
    shots.capture("compact_changed_settings")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactConcurrencyMenu() {
    page(Fixtures.download())
    shots.tap(RowId.MULTI_THREAD_DOWNLOAD)
    shots.capture("compact_concurrency_menu")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expanded() {
    page(Fixtures.download())
    shots.capture("expanded")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedEnd() {
    page(Fixtures.download())
    shots.scrollTo(RowId.ARCHIVE_METADATA)
    shots.capture("expanded_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNotEmptyWarning() {
    page(Fixtures.with(Fixtures.download(), warning()))
    shots.capture("compact_not_empty_warning")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCannotGetLocation() {
    page(Fixtures.with(Fixtures.download(), notice = "Can't get download location"))
    shots.capture("compact_cannot_get_location")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTreeUsed() {
    page(Fixtures.download(location = "/storage/emulated/0/Comics"))
    shots.capture("compact_tree_used")
  }
}
