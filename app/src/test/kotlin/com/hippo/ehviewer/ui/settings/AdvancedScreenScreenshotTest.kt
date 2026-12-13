package com.hippo.ehviewer.ui.settings

import android.app.Application
import android.net.Uri
import androidx.activity.ComponentActivity
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.core.app.ActivityOptionsCompat
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import java.io.IOException
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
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
 * The baselines without a step were recorded before the screen's state moved to Rust. `Settings` is
 * the host build's: each test writes the preferences the screen shows, and they are put back
 * afterwards. The log dump, the export and the import wait for a document the system picker
 * returns, and the favourites backup pages through the site, which no host test may reach, so those
 * steps were recorded after the move, with fakes: a registry that answers each picker at once and
 * sources that record each step.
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

  /** The steps the fake sources ran; the rows' jobs run them on other threads. */
  private val steps = CopyOnWriteArrayList<String>()

  /** What each picker was launched with. */
  private val launched = CopyOnWriteArrayList<String>()
  private var picked: Uri? = null
  private var failing: String? = null
  private var pages =
    listOf(
      FavoritesPage(2, listOf(3, 2), hasNext = true),
      FavoritesPage(3, listOf(3, 2), hasNext = false),
    )
  private var delay: suspend () -> Unit = {}

  private fun step(name: String) {
    steps += name
    if (name.substringBefore(' ') == failing) throw IOException(name)
  }

  private val sources =
    object : AdvancedSources<Uri> {
      override suspend fun dumpLog(document: Uri) = step("dump ${document.lastPathSegment}")

      override suspend fun exportDatabase(document: Uri) =
        step("export ${document.lastPathSegment}")

      override suspend fun importDatabase(document: Uri) =
        step("import ${document.lastPathSegment}")

      override fun favoritesBackup() =
        object : FavoritesBackup {
          private var page = -1

          override suspend fun load(next: Boolean): FavoritesPage {
            step("load $next")
            page++
            return pages[page]
          }

          override suspend fun store() = step("store")
        }

      override suspend fun downloadDelay() {
        step("delay")
        delay()
      }
    }

  /** Answers each picker at once with [picked], as the system picker returns. */
  private val registryOwner =
    object : ActivityResultRegistryOwner {
      override val activityResultRegistry =
        object : ActivityResultRegistry() {
          override fun <I, O> onLaunch(
            requestCode: Int,
            contract: ActivityResultContract<I, O>,
            input: I,
            options: ActivityOptionsCompat?,
          ) {
            launched += input.toString()
            dispatchResult(requestCode, picked)
          }
        }
    }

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

  private fun showWithFakes(prefs: Prefs = Prefs()) {
    runBlocking { write(prefs) }
    host.show(
      LocalAdvancedSources provides { sources },
      LocalActivityResultRegistryOwner provides registryOwner,
    ) {
      AdvancedScreen(EmptyDestinationsNavigator)
    }
  }

  private fun tap(id: Int) = composeRule.onNodeWithText(text(id)).performScrollTo().performClick()

  private fun awaitText(text: String) =
    composeRule.waitUntil(TIMEOUT) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

  private fun awaitSteps(vararg expected: String) {
    composeRule.waitUntil(TIMEOUT) { steps.size >= expected.size }
    assertEquals(expected.toList(), steps.toList())
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  private fun text(id: Int, arg: String) = composeRule.activity.getString(id, arg)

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

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLogDumped() {
    picked = LOG
    showWithFakes()
    tap(R.string.settings_advanced_dump_logcat)
    awaitText(text(R.string.settings_advanced_dump_logcat_to, LOG.path!!))
    host.capture("compact_log_dumped")
    assertEquals(listOf("dump log.zip"), steps.toList())
    assertTrue(launched.single().matches(Regex("log-.+\\.zip")), launched.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLogDumpFailed() {
    picked = LOG
    failing = "dump"
    showWithFakes()
    tap(R.string.settings_advanced_dump_logcat)
    awaitText(text(R.string.settings_advanced_dump_logcat_failed))
    host.capture("compact_log_dump_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedPickerRunsNothing() {
    showWithFakes()
    tap(R.string.settings_advanced_dump_logcat)
    composeRule.waitUntil(TIMEOUT) { launched.isNotEmpty() }
    composeRule.waitForIdle()
    assertEquals(emptyList(), steps.toList())
    composeRule
      .onNodeWithText(text(R.string.settings_advanced_dump_logcat_failed))
      .assertDoesNotExist()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactExported() {
    picked = DATABASE
    showWithFakes()
    tap(R.string.settings_advanced_export_data)
    awaitText(text(R.string.settings_advanced_export_data_to, DATABASE.path!!))
    host.capture("compact_exported")
    assertEquals(listOf("export data.db"), steps.toList())
    assertTrue(launched.single().matches(Regex(".+\\.db")), launched.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactImportFailed() {
    picked = DATABASE
    failing = "import"
    showWithFakes()
    tap(R.string.settings_advanced_import_data)
    awaitText(text(R.string.cant_read_the_file))
    host.capture("compact_import_failed")
    assertEquals(listOf("application/octet-stream"), launched.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anImportedDatabaseSaysSo() {
    picked = DATABASE
    showWithFakes()
    tap(R.string.settings_advanced_import_data)
    awaitText(text(R.string.settings_advanced_import_data_successfully))
    assertEquals(listOf("import data.db"), steps.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupProgress() {
    delay = { CompletableDeferred<Unit>().await() }
    showWithFakes(Prefs(signedIn = true))
    tap(R.string.settings_advanced_backup_favorite)
    awaitText(text(R.string.settings_advanced_backup_favorite_start, "(2/5)"))
    host.capture("compact_backup_progress")
    assertEquals(listOf("load false", "store", "delay"), steps.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theBackupStoresEveryPage() {
    showWithFakes(Prefs(signedIn = true))
    tap(R.string.settings_advanced_backup_favorite)
    awaitSteps("load false", "store", "delay", "load true", "store")
    awaitText(text(R.string.settings_advanced_backup_favorite_start, "(2/5)"))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupNothing() {
    pages = listOf(FavoritesPage(0, emptyList(), hasNext = false))
    showWithFakes(Prefs(signedIn = true))
    tap(R.string.settings_advanced_backup_favorite)
    awaitText(text(R.string.settings_advanced_backup_favorite_nothing))
    host.capture("compact_backup_nothing")
    assertEquals(listOf("load false"), steps.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupFailed() {
    failing = "load"
    showWithFakes(Prefs(signedIn = true))
    tap(R.string.settings_advanced_backup_favorite)
    awaitText(text(R.string.settings_advanced_backup_favorite_failed))
    host.capture("compact_backup_failed")
  }

  private companion object {
    const val TIMEOUT = 5_000L
    val LOG: Uri = Uri.parse("file:///storage/emulated/0/Download/log.zip")
    val DATABASE: Uri = Uri.parse("file:///storage/emulated/0/Download/data.db")
  }
}
