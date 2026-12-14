package com.hippo.ehviewer.ui.settings

import android.app.Application
import android.content.ActivityNotFoundException
import android.net.Uri
import android.os.Environment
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
import com.ehviewer.core.files.toUri
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.download.downloadLocation
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.util.displayPath
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import okio.Path
import okio.Path.Companion.toOkioPath
import okio.Path.Companion.toPath
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowEnvironment

private const val SCREENSHOTS = "src/test/screenshots/download"

/**
 * Screenshot gate for [DownloadScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines with the app's sources were recorded before the screen's state moved to Rust. A
 * picked tree that works needs a documents provider, and the app directory fallback needs Android
 * before 10, which the host lacks, so those steps were recorded after the move, with fake sources.
 * `Settings` is the host build's: each test writes the download location and the preferences the
 * screen shows, and they are put back afterwards; the media scan switch is left alone, as changing
 * it writes or removes a `.nomedia` file in the download location. The location picker is a
 * registry that answers at once, or finds no picker. The default download directory is
 * Robolectric's external storage, a temporary directory, which only the tests that need it mount
 * and fill. The default directory's path is random, so the screens that show it are checked without
 * a capture.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class DownloadScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  /** The stored download location, as `downloadLocation` keeps it. */
  private data class Location(
    val scheme: String?,
    val authority: String?,
    val path: String?,
    val query: String?,
    val fragment: String?,
  )

  /** The preferences the screen shows, besides the media scan. */
  private data class Prefs(
    val concurrency: Int = 3,
    val delay: Int = 1000,
    val timeoutSpeed: Int = 6,
    val preload: Int = 5,
    val originImage: Boolean = false,
    val saveAsCbz: Boolean = false,
    val archiveMetadata: Boolean = true,
  )

  private var savedLocation = Location(null, null, null, null, null)
  private var savedPrefs = Prefs()

  /** What the picker was launched with, and the document it returns. */
  private val launched = CopyOnWriteArrayList<String>()
  private var picked: Uri? = null
  private var pickerMissing = false

  /** The steps the fake sources ran; the row's job runs them on another thread. */
  private val steps = CopyOnWriteArrayList<String>()
  private var legacy = false
  private var granted = false

  private val fakeSources =
    object : DownloadLocationSources<Uri> {
      override val legacyStorage
        get() = legacy

      override fun defaultDirectory(): Path? = null

      override fun removeIfEmpty(directory: Path) = error("No default directory")

      override fun releasePermissions() {
        steps += "release"
      }

      override suspend fun requestStoragePermission(): Boolean {
        steps += "ask"
        return granted
      }

      override suspend fun treeDirectory(tree: Uri): Path {
        steps += "tree ${tree.lastPathSegment}"
        return PICKED_LOCATION.toPath()
      }

      override suspend fun appDirectory(): Path {
        steps += "app"
        return APP_LOCATION.toPath()
      }
    }

  /** The files a test put in the default download directory. */
  private val created = mutableListOf<File>()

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
            if (pickerMissing) throw ActivityNotFoundException()
            dispatchResult(requestCode, picked)
          }
        }
    }

  private fun readLocation() =
    with(Settings) {
      Location(downloadScheme, downloadAuthority, downloadPath, downloadQuery, downloadFragment)
    }

  private fun writeLocation(location: Location) {
    with(Settings) {
      downloadScheme = location.scheme
      downloadAuthority = location.authority
      downloadPath = location.path
      downloadQuery = location.query
      downloadFragment = location.fragment
    }
    awaitWritten { readLocation() == location }
  }

  /** `Settings` writes a location in the background. */
  private fun awaitWritten(condition: () -> Boolean) {
    val deadline = System.nanoTime() + TIMEOUT * 1_000_000
    while (!condition()) {
      check(System.nanoTime() < deadline) { "Settings did not take the location" }
      Thread.sleep(10)
    }
  }

  @Before
  fun saveSettings() {
    savedLocation = readLocation()
    savedPrefs =
      Prefs(
        Settings.multiThreadDownload.value,
        Settings.downloadDelay.value,
        Settings.timeoutSpeed.value,
        Settings.preloadImage.value,
        Settings.downloadOriginImage.value,
        Settings.saveAsCbz.value,
        Settings.archiveMetadata.value,
      )
  }

  @After
  fun restore() {
    created.asReversed().forEach { it.delete() }
    runBlocking { write(savedPrefs) }
    writeLocation(savedLocation)
  }

  private suspend fun write(prefs: Prefs) = Settings.withMutableSnapshot {
    it[Settings.multiThreadDownload] = prefs.concurrency
    it[Settings.downloadDelay] = prefs.delay
    it[Settings.timeoutSpeed] = prefs.timeoutSpeed
    it[Settings.preloadImage] = prefs.preload
    it[Settings.downloadOriginImage] = prefs.originImage
    it[Settings.saveAsCbz] = prefs.saveAsCbz
    it[Settings.archiveMetadata] = prefs.archiveMetadata
  }

  /**
   * Makes [path] the location. The setter writes the five fields one by one in the background, and
   * the location can read as [path] before they all land (at once, when the default directory is
   * [path]), so this waits for the fields it writes.
   */
  private fun useLocation(path: String) {
    val written =
      with(path.toPath().toUri()) {
        Location(scheme, encodedAuthority, encodedPath, encodedQuery, encodedFragment)
      }
    downloadLocation = path.toPath()
    awaitWritten { readLocation() == written }
  }

  /**
   * Mounts Robolectric's external storage and returns the default download directory, which holds a
   * file when [filled]. Fails unless the directory is in the temporary directory.
   */
  private fun defaultDirectory(filled: Boolean): File {
    ShadowEnvironment.setExternalStorageState(Environment.MEDIA_MOUNTED)
    val app = composeRule.activity.application
    val dir = File(checkNotNull(app.getExternalFilesDir(null)), "download")
    val temp = File(System.getProperty("java.io.tmpdir")!!).canonicalPath
    check(dir.canonicalPath.startsWith(temp)) { "$dir is not a temporary directory" }
    if (dir.mkdirs()) created += dir
    if (filled) {
      val file = File(dir, "kept.cbz")
      file.writeText("kept")
      created += file
    }
    return dir
  }

  private fun showScreen(prefs: Prefs = Prefs(), location: String = FIXED_LOCATION) {
    runBlocking { write(prefs) }
    useLocation(location)
    host.show(LocalActivityResultRegistryOwner provides registryOwner) {
      DownloadScreen(EmptyDestinationsNavigator)
    }
  }

  private fun showWithFakes() {
    useLocation(FIXED_LOCATION)
    host.show(
      LocalActivityResultRegistryOwner provides registryOwner,
      LocalDownloadLocationSources provides { fakeSources },
    ) {
      DownloadScreen(EmptyDestinationsNavigator)
    }
  }

  private fun tapLocation() =
    composeRule.onNodeWithText(text(R.string.settings_download_download_location)).performClick()

  private fun awaitText(text: String) =
    composeRule.waitUntil(TIMEOUT) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

  private fun text(id: Int) = composeRule.activity.getString(id)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTop() {
    showScreen()
    host.capture("compact_top")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactChangedSettings() {
    showScreen(
      Prefs(
        concurrency = 7,
        delay = 0,
        timeoutSpeed = 9,
        preload = 13,
        originImage = true,
        saveAsCbz = true,
        archiveMetadata = false,
      )
    )
    host.capture("compact_changed_settings")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactConcurrencyMenu() {
    showScreen()
    composeRule.onNodeWithText(text(R.string.settings_download_concurrency)).performClick()
    host.capture("compact_concurrency_menu")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expanded() {
    showScreen()
    host.capture("expanded")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedEnd() {
    showScreen()
    composeRule.onNodeWithText(text(R.string.settings_download_archive_metadata)).performScrollTo()
    host.capture("expanded_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNotEmptyWarning() {
    defaultDirectory(filled = true)
    showScreen()
    tapLocation()
    awaitText(text(R.string.default_download_dir_not_empty))
    host.capture("compact_not_empty_warning")
    assertEquals(emptyList(), launched.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aResetGoesBackToTheDefaultDirectory() {
    val dir = defaultDirectory(filled = true)
    showScreen()
    tapLocation()
    awaitText(text(R.string.reset_download_location))
    composeRule.onNodeWithText(text(R.string.reset_download_location)).performClick()
    awaitWritten { downloadLocation == dir.toOkioPath() }
    awaitText(checkNotNull(dir.toOkioPath().toUri().displayPath))
    assertEquals(emptyList(), launched.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun atTheDefaultDirectoryTheWarningOnlyCancels() {
    val dir = defaultDirectory(filled = true)
    showScreen(location = dir.path)
    tapLocation()
    awaitText(text(R.string.default_download_dir_not_empty))
    composeRule.onNodeWithText(text(R.string.reset_download_location)).assertDoesNotExist()
    composeRule.onNodeWithText(text(android.R.string.cancel)).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithText(text(R.string.default_download_dir_not_empty)).assertDoesNotExist()
    assertEquals(dir.toOkioPath(), downloadLocation)
    assertEquals(emptyList(), launched.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun pickingANewLocationOpensThePicker() {
    defaultDirectory(filled = true)
    showScreen()
    tapLocation()
    awaitText(text(R.string.pick_new_download_location))
    composeRule.onNodeWithText(text(R.string.pick_new_download_location)).performClick()
    composeRule.waitUntil(TIMEOUT) { launched.isNotEmpty() }
    assertEquals(listOf("null"), launched.toList())
    assertEquals(FIXED_LOCATION.toPath(), downloadLocation)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anEmptyDefaultDirectoryIsRemovedAndThePickerOpens() {
    val dir = defaultDirectory(filled = false)
    showScreen()
    tapLocation()
    composeRule.waitUntil(TIMEOUT) { launched.isNotEmpty() }
    composeRule.waitForIdle()
    assertFalse(dir.exists())
    composeRule.onNodeWithText(text(R.string.default_download_dir_not_empty)).assertDoesNotExist()
    assertEquals(FIXED_LOCATION.toPath(), downloadLocation)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCannotGetLocation() {
    pickerMissing = true
    showScreen()
    tapLocation()
    awaitText(text(R.string.settings_download_cant_get_download_location))
    host.capture("compact_cannot_get_location")
    assertEquals(listOf("null"), launched.toList())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPickedTreeThatIsNoDirectoryIsRejected() {
    picked = TREE
    showScreen()
    tapLocation()
    awaitText(text(R.string.settings_download_cant_get_download_location))
    assertEquals(FIXED_LOCATION.toPath(), downloadLocation)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedPickerKeepsTheLocation() {
    showScreen()
    tapLocation()
    composeRule.waitUntil(TIMEOUT) { launched.isNotEmpty() }
    composeRule.waitForIdle()
    composeRule
      .onNodeWithText(text(R.string.settings_download_cant_get_download_location))
      .assertDoesNotExist()
    assertEquals(FIXED_LOCATION.toPath(), downloadLocation)
    assertTrue(composeRule.onAllNodesWithText(FIXED_LOCATION).fetchSemanticsNodes().isNotEmpty())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTreeUsed() {
    picked = PICKED_TREE
    showWithFakes()
    tapLocation()
    awaitText(PICKED_LOCATION)
    host.capture("compact_tree_used")
    assertEquals(listOf("tree primary:Comics"), steps.toList())
    assertEquals(PICKED_LOCATION.toPath(), downloadLocation)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun oldAndroidWithoutAPickerUsesTheAppDirectoryOnceAllowed() {
    pickerMissing = true
    legacy = true
    granted = true
    showWithFakes()
    tapLocation()
    awaitText(APP_LOCATION)
    assertEquals(listOf("ask", "app"), steps.toList())
    composeRule
      .onNodeWithText(text(R.string.settings_download_cant_get_download_location))
      .assertDoesNotExist()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun oldAndroidWithoutStorageAccessIsUnavailable() {
    pickerMissing = true
    legacy = true
    showWithFakes()
    tapLocation()
    awaitText(text(R.string.settings_download_cant_get_download_location))
    assertEquals(listOf("ask"), steps.toList())
    assertEquals(FIXED_LOCATION.toPath(), downloadLocation)
  }

  private companion object {
    const val TIMEOUT = 5_000L
    const val FIXED_LOCATION = "/storage/emulated/0/EhViewer"
    const val PICKED_LOCATION = "/storage/emulated/0/Comics"
    const val APP_LOCATION = "/storage/emulated/0/Download/EhViewer"
    val PICKED_TREE: Uri =
      Uri.parse("content://com.android.externalstorage.documents/tree/primary%3AComics")
    val TREE: Uri =
      Uri.parse("content://com.android.externalstorage.documents/tree/primary%3AEhViewer")
  }
}
