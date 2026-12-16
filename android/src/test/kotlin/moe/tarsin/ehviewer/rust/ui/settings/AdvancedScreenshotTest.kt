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
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsKind

/** The advanced page and its notices in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class AdvancedScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "advanced")

  private fun page(snapshot: uniffi.ehviewer.SettingsSnapshot) =
    shots.settings(snapshot, SettingsKind.ADVANCED, "Advanced")

  private fun notice(id: RowId, text: String, signedIn: Boolean = false) {
    val shell = page(Fixtures.advanced(signedIn))
    shots.scrollTo(id)
    shots.update(shell, Fixtures.with(Fixtures.advanced(signedIn), notice = text))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedOut() {
    page(Fixtures.advanced())
    shots.capture("compact_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedInEnd() {
    page(Fixtures.advanced(signedIn = true))
    shots.scrollTo(RowId.OPEN_BY_DEFAULT)
    shots.capture("compact_signed_in_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactChangedSettings() {
    page(Fixtures.advanced(changed = true))
    shots.capture("compact_changed_settings")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLanguageMenu() {
    page(Fixtures.advanced())
    shots.tap(RowId.APP_LANGUAGE)
    shots.capture("compact_language_menu")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedIn() {
    page(Fixtures.advanced(signedIn = true))
    shots.capture("expanded_signed_in")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedInEnd() {
    page(Fixtures.advanced(signedIn = true))
    shots.scrollTo(RowId.OPEN_BY_DEFAULT)
    shots.capture("expanded_signed_in_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLogDumped() {
    notice(RowId.DUMP_LOG, "Logcat dumped to /storage/emulated/0/Download/log.zip")
    shots.capture("compact_log_dumped")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLogDumpFailed() {
    notice(RowId.DUMP_LOG, "Dump logcat failed")
    shots.capture("compact_log_dump_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactExported() {
    notice(RowId.EXPORT_DATA, "Exported data to /storage/emulated/0/Download/data.db")
    shots.capture("compact_exported")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactImportFailed() {
    notice(RowId.IMPORT_DATA, "Can't read the file")
    shots.capture("compact_import_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupProgress() {
    notice(RowId.BACKUP_FAVORITES, "Backing up favorite list (2/5)", signedIn = true)
    shots.capture("compact_backup_progress")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupNothing() {
    notice(RowId.BACKUP_FAVORITES, "Nothing to backup", signedIn = true)
    shots.capture("compact_backup_nothing")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupFailed() {
    notice(RowId.BACKUP_FAVORITES, "Backup favorite list failed", signedIn = true)
    shots.capture("compact_backup_failed")
  }
}
