package com.hippo.ehviewer.ui

import android.Manifest
import android.app.Application
import android.content.Intent
import androidx.activity.ComponentActivity
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.paging.PagingSource
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryInfo.Companion.NOT_FAVORITED
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.download.DownloadService
import com.hippo.ehviewer.ui.destinations.ReaderScreenDestination
import com.hippo.ehviewer.ui.screen.HistoryScreen
import com.hippo.ehviewer.ui.screen.RecordingNavigator
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.LocalGlobalDialogState
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.forms.FormDataContent
import io.ktor.http.HttpMethod
import kotlin.concurrent.thread
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/common_operations"

/** How long a test waits for the database, the site or a dialog. */
private const val WAIT_MILLIS = 5_000L

/** The time between two stored visits. */
private const val VISIT_GAP_MILLIS = 5L

/** More rows than any test stores. */
private const val PAGE_SIZE = 20

/** The download labels the tests that pick one store. */
private val LABELS = listOf("Label A", "Label B")

/** The site's favourite categories, which the favourite chooser lists. */
private val CATEGORIES = listOf("Read later", "Series") + (2..9).map { "Shelf $it" }

/** The note the site keeps for a gallery in a cloud category. */
private const val SAVED_NOTE = "Saved note"

/**
 * Screenshot and interaction gate for the gallery actions every list shares (`CommonOperations`,
 * ADR 0009: render-only refactors keep pixels and interactions): the long-press menu and the
 * download, label, favourite, removal and move steps it starts, rendered by [ScreenshotHost].
 *
 * The baselines were recorded before these steps move to Rust. The menu opens from [HistoryScreen];
 * the steps only the detail and downloads screens start run from a bare host that calls them. The
 * history, local favourites, downloads and labels live in the host build's `eh.db`, the download
 * service's starts are kept by Robolectric, and [FakeSite] answers the favourite popups. Each test
 * puts back what it stored and the settings the steps write.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class CommonOperationsScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** Whether the site takes a favourite change. */
  private var accepts = true

  private val site = FakeSite { request ->
    when {
      !request.isPopup() -> null
      request.method == HttpMethod.Get ->
        "<html><body><textarea name=\"favnote\">$SAVED_NOTE</textarea></body></html>"
      else -> "<html><body></body></html>".takeIf { accepts }
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(KeepOperationSettings())
      .around(site)
      .around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  private lateinit var dialogs: DialogState
  private lateinit var activity: MainActivity
  private lateinit var scope: CoroutineScope

  /** The download manager starts off the main thread; the app grants notifications. */
  @Before
  fun startDownloads() {
    thread { DownloadManager.hashCode() }.join()
    shadowOf(ApplicationProvider.getApplicationContext<Application>())
      .grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
  }

  /** Removes what the tests stored: history, favourites, downloads and labels. */
  @After
  fun clearStored() {
    runBlocking {
      EhDB.clearHistoryInfo()
      EhDB.removeLocalFavorites(GALLERIES)
      GALLERIES.filter { DownloadManager.containDownloadInfo(it.gid) }
        .forEach { DownloadManager.deleteDownload(it.gid) }
      LABELS.filter { DownloadManager.containLabel(it) }.forEach { DownloadManager.deleteLabel(it) }
    }
  }

  // Galleries, labels and downloads.

  private fun storeLabels() = runBlocking { LABELS.forEach { DownloadManager.addLabel(it) } }

  /** Stores [gallery] as a finished download in [label]. */
  private fun storeDownload(gallery: BaseGalleryInfo, label: String? = null) = runBlocking {
    val info =
      DownloadInfo(gallery.asEntity(), null).apply {
        this.label = label
        state = DownloadInfo.STATE_FINISH
      }
    EhDB.putDownloadInfo(info)
    DownloadManager.adoptImported(emptyList(), listOf(info))
  }

  private fun storeLocalFavorite(gallery: BaseGalleryInfo) = runBlocking {
    EhDB.putLocalFavorites(gallery)
  }

  private fun isLocalFavorite(gallery: BaseGalleryInfo) = runBlocking {
    EhDB.containLocalFavorites(gallery.gid)
  }

  private fun storedHistory() = runBlocking {
    (EhDB.historyLazyList.load(PagingSource.LoadParams.Refresh(null, PAGE_SIZE, false))
        as PagingSource.LoadResult.Page)
      .data
      .map { it.gid }
  }

  // Hosts.

  /** Shows the history with [PLAIN] above [KEPT] (a downloaded local favourite). */
  private fun showHistory(signedIn: Boolean = false) {
    Settings.hasSignedIn.value = signedIn
    storeDownload(KEPT)
    storeLocalFavorite(KEPT)
    runBlocking {
      for (gallery in listOf(KEPT, PLAIN)) {
        EhDB.putHistoryInfo(gallery)
        // The store times each visit in milliseconds; keep the visits apart.
        delay(VISIT_GAP_MILLIS)
      }
    }
    host.show(
      LocalNavDrawerState provides DrawerState(DrawerValue.Closed),
      LocalDrawerHandle provides mutableStateListOf(),
    ) {
      HistoryScreen(navigator)
    }
    awaitText(PLAIN.title!!)
  }

  /** Shows a bare host whose dialogs, activity and scope [runStep] uses. */
  private fun showBare(signedIn: Boolean = false) {
    Settings.hasSignedIn.value = signedIn
    host.show {
      dialogs = LocalGlobalDialogState.current
      activity = LocalContext.current as MainActivity
      scope = rememberCoroutineScope()
    }
  }

  /** Runs [step] the way a screen does: in its scope, with its dialogs and activity. */
  private fun runStep(step: suspend context(DialogState, MainActivity) () -> Unit) {
    composeRule.runOnUiThread { scope.launch { step(dialogs, activity) } }
    awaitIdle()
  }

  // Interactions.

  private fun string(id: Int, vararg args: Any): String = composeRule.activity.getString(id, *args)

  private fun awaitIdle() {
    repeat(20) {
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
  }

  private fun awaitUntil(condition: () -> Boolean) {
    val end = System.currentTimeMillis() + WAIT_MILLIS
    while (!condition()) {
      check(System.currentTimeMillis() < end) { "Timed out" }
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
    awaitIdle()
  }

  private fun awaitText(text: String) = awaitUntil {
    composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
  }

  private fun shows(text: String) =
    composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()

  private fun longPress(gallery: BaseGalleryInfo) {
    composeRule.onNodeWithText(gallery.title!!).performTouchInput { longClick() }
    awaitText(string(R.string.read))
  }

  /** Taps [item] in the dialog that shows. */
  private fun pick(item: String) {
    awaitUntil {
      composeRule
        .onAllNodes(hasText(item) and hasClickAction() and hasAnyAncestor(isDialog()))
        .fetchSemanticsNodes()
        .isNotEmpty()
    }
    composeRule
      .onNode(hasText(item) and hasClickAction() and hasAnyAncestor(isDialog()))
      .performClick()
    awaitIdle()
  }

  /** Taps the dialog's check box, labelled [label]. */
  private fun check(label: String) {
    composeRule.onNode(hasText(label) and hasAnyAncestor(isDialog())).performClick()
    awaitIdle()
  }

  private fun confirm() = pick(string(android.R.string.ok))

  private fun cancel() = pick(string(android.R.string.cancel))

  /** The services the steps started, oldest first. */
  private fun startedServices(): List<Intent> {
    val application = shadowOf(composeRule.activity.application)
    return generateSequence { application.nextStartedService }.toList()
  }

  private fun awaitService(): List<Intent> {
    val application = shadowOf(composeRule.activity.application)
    awaitUntil { application.peekNextStartedService() != null }
    return startedServices()
  }

  private fun Intent.label() = getStringExtra(DownloadService.KEY_LABEL)

  private fun HttpRequestData.isPopup() =
    url.host == "e-hentai.org" && url.encodedPath == "/gallerypopups.php"

  private fun HttpRequestData.form() = (body as FormDataContent).formData

  private fun posts() = site.requests.filter { it.isPopup() && it.method == HttpMethod.Post }

  // The menu.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGalleryActions() {
    showHistory()
    longPress(PLAIN)
    host.capture("compact_gallery_actions")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDownloadedActions() {
    showHistory()
    longPress(KEPT)
    awaitText(string(R.string.download_move_dialog_title))
    host.capture("compact_downloaded_actions")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun readingRecordsTheVisitAndOpensTheReader() {
    showHistory()
    composeRule.onNodeWithText(KEPT.title!!).performTouchInput { longClick() }
    awaitText(string(R.string.read))
    pick(string(R.string.read))
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
    assertTrue(navigator.routes.single().startsWith(ReaderScreenDestination.baseRoute))
    assertEquals(listOf(KEPT.gid, PLAIN.gid), storedHistory())
  }

  // Downloads.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLabelChooser() {
    storeLabels()
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.download))
    awaitText(string(R.string.remember_download_label))
    host.capture("compact_label_chooser")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDownloadWithoutLabelsStartsAtOnce() {
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.download))
    val started = awaitService()
    assertEquals(listOf(DownloadService.ACTION_START), started.map { it.action })
    assertNull(started.single().label())
    assertFalse(shows(string(R.string.remember_download_label)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDefaultLabelStartsWithoutAsking() {
    storeLabels()
    Settings.hasDefaultDownloadLabel = true
    Settings.defaultDownloadLabel = LABELS[1]
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.download))
    val started = awaitService()
    assertEquals(listOf(LABELS[1]), started.map { it.label() })
    assertFalse(shows(string(R.string.remember_download_label)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aMissingDefaultLabelAsks() {
    storeLabels()
    Settings.hasDefaultDownloadLabel = true
    Settings.defaultDownloadLabel = "Gone"
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.download))
    awaitText(string(R.string.remember_download_label))
    pick(string(R.string.default_download_label_name))
    val started = awaitService()
    assertEquals(listOf<String?>(null), started.map { it.label() })
    assertFalse(Settings.hasDefaultDownloadLabel)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aRememberedLabelBecomesTheDefault() {
    storeLabels()
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.download))
    awaitText(string(R.string.remember_download_label))
    check(string(R.string.remember_download_label))
    pick(LABELS[0])
    val started = awaitService()
    assertEquals(listOf(LABELS[0]), started.map { it.label() })
    assertTrue(Settings.hasDefaultDownloadLabel)
    assertEquals(LABELS[0], Settings.defaultDownloadLabel)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun existingDownloadsResumeAndNewOnesStart() {
    storeDownload(KEPT)
    showBare()
    runStep { startDownload(false, KEPT, PLAIN) }
    val started = awaitService()
    assertEquals(
      listOf(DownloadService.ACTION_START_RANGE, DownloadService.ACTION_START),
      started.map { it.action },
    )
    assertEquals(
      listOf(KEPT.gid),
      started.first().getLongArrayExtra(DownloadService.KEY_GID_LIST)!!.toList(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun onlyExistingDownloadsResumeWithoutAsking() {
    storeLabels()
    storeDownload(KEPT)
    showBare()
    runStep { startDownload(false, KEPT) }
    val started = awaitService()
    assertEquals(listOf(DownloadService.ACTION_START_RANGE), started.map { it.action })
    assertFalse(shows(string(R.string.remember_download_label)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aForcedDownloadSkipsTheLabels() {
    storeLabels()
    showBare()
    runStep { startDownload(true, PLAIN) }
    val started = awaitService()
    assertEquals(listOf<String?>(null), started.map { it.label() })
    assertFalse(shows(string(R.string.remember_download_label)))
  }

  // Removal.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRemoveDownload() {
    showHistory()
    longPress(KEPT)
    pick(string(R.string.delete_downloads))
    awaitText(string(R.string.download_remove_dialog_check_text))
    host.capture("compact_remove_download")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun removingADownloadKeepsTheFileChoice() {
    Settings.removeImageFiles = false
    showHistory()
    longPress(KEPT)
    pick(string(R.string.delete_downloads))
    confirm()
    awaitUntil { !DownloadManager.containDownloadInfo(KEPT.gid) }
    assertFalse(Settings.removeImageFiles)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCheckedFileChoiceIsRemembered() {
    Settings.removeImageFiles = false
    showHistory()
    longPress(KEPT)
    pick(string(R.string.delete_downloads))
    check(string(R.string.download_remove_dialog_check_text))
    confirm()
    awaitUntil { !DownloadManager.containDownloadInfo(KEPT.gid) }
    assertTrue(Settings.removeImageFiles)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCancelledRemovalKeepsTheDownload() {
    showHistory()
    longPress(KEPT)
    pick(string(R.string.delete_downloads))
    cancel()
    assertTrue(DownloadManager.containDownloadInfo(KEPT.gid))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun removingSeveralDownloadsRemovesEach() {
    Settings.removeImageFiles = false
    storeDownload(KEPT)
    storeDownload(PLAIN)
    showBare()
    val infos = listOf(KEPT, PLAIN).map { DownloadManager.getDownloadInfo(it.gid)!! }
    runStep { confirmRemoveDownloadRange(infos) }
    awaitText(string(R.string.download_remove_dialog_message_2, 2))
    check(string(R.string.download_remove_dialog_check_text))
    confirm()
    awaitUntil { listOf(KEPT, PLAIN).none { DownloadManager.containDownloadInfo(it.gid) } }
    assertTrue(Settings.removeImageFiles)
  }

  // Favourites.

  @Test
  @Config(qualifiers = COMPACT)
  fun aSignedOutAddSavesALocalFavourite() {
    showHistory()
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    awaitUntil { isLocalFavorite(PLAIN) }
    assertEquals(emptyList(), posts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun removingALocalFavouriteForgetsIt() {
    showHistory()
    longPress(KEPT)
    pick(string(R.string.remove_from_favourites))
    awaitUntil { !isLocalFavorite(KEPT) }
    assertEquals(emptyList(), posts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDefaultCategoryAddsWithoutAsking() {
    Settings.defaultFavSlot.value = 3
    showHistory(signedIn = true)
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    awaitUntil { posts().isNotEmpty() }
    val add = posts().single()
    assertEquals(PLAIN.gid.toString(), add.url.parameters["gid"])
    assertEquals("3", add.form()["favcat"])
    assertFalse(shows(string(R.string.add_favorites_dialog_title)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aRefusedAddChangesNothing() {
    accepts = false
    Settings.defaultFavSlot.value = 3
    showHistory(signedIn = true)
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    awaitUntil { posts().isNotEmpty() }
    assertFalse(isLocalFavorite(PLAIN))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavouriteChooser() {
    showHistory(signedIn = true)
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    awaitText(string(R.string.add_favorites_dialog_title))
    host.capture("compact_favourite_chooser")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPickedCategorySendsTheNote() {
    showHistory(signedIn = true)
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    awaitText(string(R.string.add_favorites_dialog_title))
    composeRule
      .onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))
      .performTextReplacement("New note")
    pick(CATEGORIES[2])
    awaitUntil { posts().isNotEmpty() }
    val add = posts().single()
    assertEquals("2", add.form()["favcat"])
    assertEquals("New note", add.form()["favnote"])
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun pickingLocalSavesALocalFavourite() {
    showHistory(signedIn = true)
    longPress(PLAIN)
    pick(string(R.string.add_to_favourites))
    pick(string(R.string.local_favorites))
    awaitUntil { isLocalFavorite(PLAIN) }
    assertEquals(emptyList(), posts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCloudFavouriteChooser() {
    showBare(signedIn = true)
    val gallery = cloud()
    runStep { modifyFavorites(gallery) }
    awaitText(SAVED_NOTE)
    host.capture("compact_cloud_favourite_chooser")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theChoosersRemoveRowRemovesTheCloudFavourite() {
    showBare(signedIn = true)
    val gallery = cloud()
    runStep { modifyFavorites(gallery) }
    awaitText(SAVED_NOTE)
    pick(string(R.string.remove_from_favourites))
    awaitUntil { posts().isNotEmpty() }
    assertEquals(gallery.gid.toString(), posts().single().url.parameters["gid"])
    awaitUntil { gallery.favoriteSlot == NOT_FAVORITED }
    assertNull(gallery.favoriteNote)
  }

  // Labels.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactMoveLabel() {
    storeLabels()
    showHistory()
    longPress(KEPT)
    pick(string(R.string.download_move_dialog_title))
    awaitText(LABELS[1])
    host.capture("compact_move_label")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingADownloadChangesItsLabel() {
    storeLabels()
    showHistory()
    longPress(KEPT)
    pick(string(R.string.download_move_dialog_title))
    pick(LABELS[1])
    awaitUntil { DownloadManager.getDownloadInfo(KEPT.gid)?.label == LABELS[1] }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingToTheDefaultClearsTheLabel() {
    storeLabels()
    storeDownload(KEPT, LABELS[0])
    showBare()
    runStep { showMoveDownloadLabel(KEPT) }
    pick(string(R.string.default_download_label_name))
    awaitUntil { DownloadManager.getDownloadInfo(KEPT.gid)?.label == null }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingSeveralDownloadsChangesEach() {
    storeLabels()
    storeDownload(KEPT)
    storeDownload(PLAIN, LABELS[1])
    showBare()
    val infos = listOf(KEPT, PLAIN).map { DownloadManager.getDownloadInfo(it.gid)!! }
    var moved: String? = null
    runStep { moved = showMoveDownloadLabelList(infos) }
    pick(LABELS[0])
    awaitUntil { moved == LABELS[0] }
    assertEquals(listOf(LABELS[0], LABELS[0]), infos.map { it.label })
  }

  /** Puts back the settings the steps write, and the favourite categories the chooser lists. */
  private class KeepOperationSettings : TestWatcher() {
    private var signedIn = false
    private var categories = emptyArray<String>()
    private var defaultSlot = NOT_FAVORITED
    private var hasDefaultLabel = false
    private var defaultLabel: String? = null
    private var removeFiles = true

    override fun starting(description: Description) {
      signedIn = Settings.hasSignedIn.value
      categories = Settings.favCat
      defaultSlot = Settings.defaultFavSlot.value
      hasDefaultLabel = Settings.hasDefaultDownloadLabel
      defaultLabel = Settings.defaultDownloadLabel
      removeFiles = Settings.removeImageFiles
      Settings.favCat = CATEGORIES.toTypedArray()
      Settings.defaultFavSlot.value = NOT_FAVORITED
      Settings.hasDefaultDownloadLabel = false
      Settings.defaultDownloadLabel = null
      Settings.removeImageFiles = true
    }

    override fun finished(description: Description) {
      Settings.hasSignedIn.value = signedIn
      Settings.favCat = categories
      Settings.defaultFavSlot.value = defaultSlot
      Settings.hasDefaultDownloadLabel = hasDefaultLabel
      Settings.defaultDownloadLabel = defaultLabel
      Settings.removeImageFiles = removeFiles
    }
  }

  private companion object {
    /** Not favourited and not downloaded. */
    val PLAIN =
      BaseGalleryInfo(
        gid = 5001,
        token = "ffffffffff",
        thumbKey = "ff/ff/ffffffffff-5001-250-350-jpg_250.jpg",
        title = "Plain sample gallery",
        category = EhUtils.DOUJINSHI,
        posted = "2026-11-05 09:15",
        uploader = "uploader five",
        rating = 4.0f,
        pages = 32,
        simpleLanguage = "EN",
      )

    /** Downloaded and a local favourite. */
    val KEPT =
      BaseGalleryInfo(
        gid = 5002,
        token = "gggggggggg",
        thumbKey = "gg/gg/gggggggggg-5002-250-350-jpg_250.jpg",
        title = "Kept sample gallery",
        category = EhUtils.MANGA,
        posted = "2026-11-06 14:40",
        uploader = "uploader six",
        rating = 3.5f,
        pages = 64,
        favoriteSlot = -1,
      )

    /** In the site's third category, with a note the app has not loaded; a step changes it. */
    fun cloud() =
      BaseGalleryInfo(
        gid = 5003,
        token = "hhhhhhhhhh",
        thumbKey = "hh/hh/hhhhhhhhhh-5003-250-350-jpg_250.jpg",
        title = "Cloud sample gallery",
        category = EhUtils.ARTIST_CG,
        posted = "2026-11-07 18:05",
        uploader = "uploader seven",
        rating = 4.5f,
        pages = 12,
        favoriteSlot = 2,
        favoriteName = "Shelf 2",
      )

    val GALLERIES = listOf(PLAIN, KEPT, cloud())
  }
}
