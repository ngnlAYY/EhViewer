package com.hippo.ehviewer.ui.screen

import android.app.Activity
import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.Environment
import androidx.activity.ComponentActivity
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.paging.PagingSource
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.download.downloadLocation
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.ui.destinations.ReaderScreenDestination
import com.hippo.ehviewer.ui.reader.ReaderScreenArgs
import io.ktor.client.request.HttpRequestData
import io.ktor.http.content.OutgoingContent
import java.io.File
import kotlin.concurrent.thread
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowEnvironment

private const val SCREENSHOTS = "src/test/screenshots/gallery_detail"

/** The gallery the sample page describes. */
private const val GID = 4_000_001L
private const val TOKEN = "c0ffee1234"
private const val DETAIL_PATH = "/g/$GID/$TOKEN"
private const val DETAIL_URL = "https://e-hentai.org/g/$GID/$TOKEN"

/** The title the sample page gives the gallery. */
private const val TITLE = "Commented gallery"

/** The directory a stored download of the gallery keeps its files in. */
private const val DIRNAME = "$GID-Commented gallery"

/** What the stored download's archive holds. */
private const val ARCHIVE_BYTES = "sample archive"

/** The page a link to the gallery opens the reader at. */
private const val LINKED_PAGE = 3

/** How long a test waits for the site, the database or a dialog. */
private const val WAIT_MILLIS = 5_000L

/** Longer than the overflow menu's and the dialogs' animations. */
private const val MENU_MILLIS = 1_000L

/** Longer than a short snackbar shows. */
private const val SNACKBAR_MILLIS = 5_000L

/** More rows than any test stores. */
private const val PAGE_SIZE = 20

/** The gallery as a list shows it, before its page loads. */
private val LISTED =
  BaseGalleryInfo(
    gid = GID,
    token = TOKEN,
    thumbKey = "c0/ff/c0ffee1234-4000001-250-350-jpg_250.jpg",
    title = "Listed sample gallery",
    category = EhUtils.DOUJINSHI,
    posted = "2020-03-01 08:00",
    uploader = "alice",
    rating = 4.5f,
    pages = 12,
  )

/** The comment block the sample page leaves out: the site's header and one comment. */
private const val COMMENTS =
  "<div id=\"chd\"><a id=\"postnewcomment\">Post New Comment</a></div>" +
    "<div class=\"c1\"><div class=\"c3\">Posted on 01 March 2020, 09:00 by: <a>alice</a></div>" +
    "<div class=\"c6\" id=\"comment_0\">Thanks for reading.</div></div>"

/** The site's answer to a tag vote: the gallery's tags with the voted one added. */
private const val VOTED_TAGS =
  "{\"tagpane\":\"<table><tr><td>language:</td><td><div class=\\\"gt\\\"><span></span>english</div>" +
    "</td></tr><tr><td>female:</td><td><div class=\\\"gtl\\\"><span class=\\\"tup\\\"></span>glasses" +
    "</div></td></tr></table>\"}"

/**
 * The gallery's page; a guest's page has no API user. The sample page shows one preview, so the
 * gallery has one page and the previews need no other page of the site.
 */
private fun detailPage(guest: Boolean) =
  FakeSite.page("gallery_detail.html")
    .replace("<!-- comments -->", COMMENTS)
    .replace("12 pages", "1 pages")
    .let { if (guest) it.replace("var apiuid = 1234;", "var apiuid = -1;") else it }

private fun HttpRequestData.isDetail() = url.encodedPath.trimEnd('/') == DETAIL_PATH

private fun HttpRequestData.isApi() = url.host == "api.e-hentai.org"

private fun HttpRequestData.fields() =
  Json.parseToJsonElement((body as OutgoingContent.ByteArrayContent).bytes().decodeToString())
    .jsonObject

/**
 * Screenshot and interaction gate for [GalleryDetailScreen]'s load and toolbar (ADR 0009:
 * render-only refactors keep pixels and interactions): loading the gallery's page or taking it from
 * the cache, the history it records, a failed load and its retry, the refresh, and the share, add
 * tag, clear cache, browser and export actions, and the snackbar a link to a page shows.
 *
 * The baselines were recorded before the screen's load and toolbar move to Rust. [FakeSite] answers
 * the gallery's page and the tag vote; the page is parsed by the app's own engine. The chooser, the
 * browser and the document picker are Robolectric's. Each test puts back the cache, the history,
 * the download, the files and the setting it touched.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryDetailScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** Which of the site's answers fail, as if the connection dropped. */
  private var detailDown = false
  private var apiDown = false

  /** Whether the site serves the page to a guest. */
  private var guest = false

  private val site = FakeSite { request ->
    when {
      request.isApi() -> VOTED_TAGS.takeUnless { apiDown }
      request.isDetail() -> detailPage(guest).takeUnless { detailDown }
      else -> null
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(site)
      .around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  private lateinit var activity: MainActivity

  private var clipboardHash = 0

  private val app
    get() = ApplicationProvider.getApplicationContext<Application>()

  /** Where a test exports the archive to. */
  private val exported
    get() = File(app.cacheDir, "exported.cbz")

  /** The default download location, which the app only uses once the directory is there. */
  private val downloads
    get() = File(app.getExternalFilesDir(null), "download")

  /** The stored download's directory. */
  private val archiveDir
    get() = File(downloads, DIRNAME)

  /** The download manager starts off the main thread, as on a device. */
  @Before
  fun startDownloads() {
    thread { DownloadManager.hashCode() }.join()
    clipboardHash = Settings.clipboardTextHashCode
  }

  /**
   * Removing the download tells the screen, which hears it on the main thread; the removal runs on
   * another thread while the main thread keeps running.
   */
  @After
  fun putBack() {
    detailCache.remove(GID)
    val worker = thread {
      runBlocking {
        EhDB.clearHistoryInfo()
        if (DownloadManager.containDownloadInfo(GID)) DownloadManager.deleteDownload(GID)
      }
    }
    while (worker.isAlive) {
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
    archiveDir.deleteRecursively()
    exported.delete()
    Settings.clipboardTextHashCode = clipboardHash
  }

  // Hosts.

  private fun show(args: GalleryDetailScreenArgs) {
    host.show {
      val context = LocalContext.current
      SideEffect { activity = context as MainActivity }
      GalleryDetailScreen(args, navigator)
    }
  }

  /** Shows the gallery as a list opens it, and waits for its page. */
  private fun showListed() {
    show(GalleryInfoArgs(LISTED))
    awaitText(TITLE)
  }

  /** Shows the gallery as a link opens it, at [page]. */
  private fun showLinked(page: Int = 0) = show(TokenArgs(GID, TOKEN, page))

  // Waiting.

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

  private fun shows(text: String, substring: Boolean = false) =
    composeRule.onAllNodesWithText(text, substring = substring).fetchSemanticsNodes().isNotEmpty()

  private fun awaitText(text: String, substring: Boolean = false) = awaitUntil {
    shows(text, substring)
  }

  /** Waits for the failed load's message, which names the page the site did not give. */
  private fun awaitError() = awaitText("No page for", substring = true)

  private fun string(id: Int, vararg args: Any): String = composeRule.activity.getString(id, *args)

  // The store.

  private fun storedHistory() = runBlocking {
    (EhDB.historyLazyList.load(PagingSource.LoadParams.Refresh(null, PAGE_SIZE, false))
        as PagingSource.LoadResult.Page)
      .data
      .map { it.gid to it.title }
  }

  /** Stores the gallery as a download in [state], with its archive when [archived]. */
  private fun storeDownload(state: Int = DownloadInfo.STATE_FINISH, archived: Boolean = true) =
    runBlocking {
      ShadowEnvironment.setExternalStorageState(Environment.MEDIA_MOUNTED)
      val temp = File(System.getProperty("java.io.tmpdir")!!).canonicalPath
      check(downloads.canonicalPath.startsWith(temp)) { "$downloads is not a temporary directory" }
      downloads.mkdirs()
      check(downloadLocation.toString() == downloads.path) { "Download location $downloadLocation" }
      val info = DownloadInfo(LISTED.asEntity(), DIRNAME).apply { this.state = state }
      EhDB.putDownloadInfo(info)
      DownloadManager.adoptImported(emptyList(), listOf(info))
      if (archived) {
        archiveDir.mkdirs()
        File(archiveDir, "$GID.cbz").writeText(ARCHIVE_BYTES)
      }
    }

  private fun detailRequests() = site.requests.count { it.isDetail() }

  private fun votes() = site.requests.filter { it.isApi() }

  // The toolbar.

  /** The top bar's buttons, left to right: back, the actions it shows, then the overflow. */
  private fun barButtons(): List<SemanticsNode> {
    val bar = 64 * composeRule.density.density
    return composeRule
      .onAllNodes(
        SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and hasClickAction()
      )
      .fetchSemanticsNodes()
      .filter { it.boundsInRoot.bottom <= bar && it.boundsInRoot.width > 0 }
      .sortedBy { it.boundsInRoot.left }
  }

  private fun tapNode(node: SemanticsNode) {
    composeRule.onNode(SemanticsMatcher("node ${node.id}") { it.id == node.id }).performClick()
    awaitIdle()
  }

  private fun tapShare() = tapNode(barButtons()[1])

  private fun openOverflow() {
    tapNode(barButtons().last())
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  /** Picks [label] from the overflow menu. */
  private fun pick(label: Int) {
    openOverflow()
    composeRule.onNodeWithText(string(label)).performClick()
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  private fun tapText(id: Int) {
    composeRule.onNodeWithText(string(id)).performClick()
    awaitIdle()
  }

  // The add tag dialog.

  private fun tagField() = composeRule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))

  /** Types [tag] and adds it with the field's button. */
  private fun addTag(tag: String) {
    tagField().performTextInput(tag)
    awaitIdle()
    val field = tagField().fetchSemanticsNode().boundsInRoot
    val button =
      composeRule
        .onAllNodes(hasClickAction() and hasAnyAncestor(isDialog()))
        .fetchSemanticsNodes()
        .single { node ->
          val bounds = node.boundsInRoot
          bounds.left >= field.left &&
            bounds.right <= field.right &&
            bounds.top >= field.top &&
            bounds.bottom <= field.bottom &&
            bounds.width < field.width / 2
        }
    tapNode(button)
  }

  // The document picker.

  private fun awaitDocumentRequest(): Intent {
    awaitUntil { shadowOf(activity).peekNextStartedActivityForResult() != null }
    return shadowOf(activity).nextStartedActivityForResult.intent
  }

  private fun answerDocument(request: Intent, uri: Uri?) {
    composeRule.runOnUiThread {
      if (uri == null) {
        shadowOf(activity).receiveResult(request, Activity.RESULT_CANCELED, null)
      } else {
        shadowOf(activity).receiveResult(request, Activity.RESULT_OK, Intent().setData(uri))
      }
    }
    awaitIdle()
  }

  // Loading.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDetail() {
    showListed()
    host.capture("compact_detail")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedDetail() {
    showListed()
    host.capture("expanded_detail")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aLoadedPageIsCachedAndRecorded() {
    showListed()
    assertEquals(1, detailRequests())
    assertEquals(TITLE, detailCache[GID]?.title)
    awaitUntil { storedHistory().isNotEmpty() }
    assertEquals(listOf(GID to TITLE), storedHistory())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCachedPageAsksTheSiteNothing() {
    detailCache[GID] = runBlocking { EhEngine.getGalleryDetail(DETAIL_URL) }
    site.requests.clear()
    showListed()
    assertEquals(0, detailRequests())
    awaitUntil { storedHistory().isNotEmpty() }
    assertEquals(listOf(GID to TITLE), storedHistory())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailedLoadKeepsTheListedGallery() {
    detailDown = true
    show(GalleryInfoArgs(LISTED))
    awaitError()
    assertNull(detailCache[GID])
    awaitUntil { storedHistory().isNotEmpty() }
    assertEquals(listOf(GID to LISTED.title), storedHistory())
    host.capture("compact_load_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailedLinkLoadShowsOnlyTheError() {
    detailDown = true
    showLinked()
    awaitError()
    awaitIdle()
    assertEquals(emptyList(), storedHistory())
    host.capture("compact_link_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theErrorRetries() {
    detailDown = true
    showLinked()
    awaitError()
    detailDown = false
    val tip =
      composeRule.onAllNodes(hasClickAction()).fetchSemanticsNodes().single {
        it.boundsInRoot.top > composeRule.density.density * 300
      }
    tapNode(tip)
    awaitText(TITLE)
    assertEquals(2, detailRequests())
    assertFalse(shows("No page for", substring = true))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun refreshLoadsThePageAgain() {
    showListed()
    pick(R.string.refresh)
    awaitUntil { detailRequests() == 2 }
    awaitText(TITLE)
    assertEquals(TITLE, detailCache[GID]?.title)
  }

  // The toolbar.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactOverflow() {
    showListed()
    openOverflow()
    host.capture("compact_overflow")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedOverflow() {
    showListed()
    openOverflow()
    host.capture("expanded_overflow")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun shareSendsTheLink() {
    showListed()
    tapShare()
    awaitUntil { shadowOf(activity).peekNextStartedActivity() != null }
    val chooser = shadowOf(activity).nextStartedActivity
    assertEquals(Intent.ACTION_CHOOSER, chooser.action)
    val send = checkNotNull(chooser.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java))
    assertEquals(Intent.ACTION_SEND, send.action)
    assertEquals(DETAIL_URL, send.getStringExtra(Intent.EXTRA_TEXT))
    assertEquals(DETAIL_URL.hashCode(), Settings.clipboardTextHashCode)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aGuestIsAskedToSignInBeforeAddingATag() {
    guest = true
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.sign_in_first))
    assertFalse(shows(string(R.string.action_add_tag_tip)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddTag() {
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.action_add_tag_tip))
    addTag("female:glasses")
    host.capture("compact_add_tag")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun addedTagsAreVotedUp() {
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.action_add_tag_tip))
    addTag("female:glasses")
    addTag("male:hat")
    tapText(android.R.string.ok)
    awaitUntil { detailCache[GID]?.tagGroups?.size == 2 }
    val fields = votes().single().fields()
    assertEquals("female:glasses,male:hat", fields.getValue("tags").jsonPrimitive.content)
    assertEquals(1, fields.getValue("vote").jsonPrimitive.int)
    awaitText("glasses")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun noTagVotesNothing() {
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.action_add_tag_tip))
    tapText(android.R.string.ok)
    awaitIdle()
    assertEquals(emptyList(), votes())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCancelledTagVotesNothing() {
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.action_add_tag_tip))
    addTag("female:glasses")
    tapText(android.R.string.cancel)
    awaitIdle()
    assertEquals(emptyList(), votes())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedVoteKeepsTheTags() {
    apiDown = true
    showListed()
    pick(R.string.action_add_tag)
    awaitText(string(R.string.action_add_tag_tip))
    addTag("female:glasses")
    tapText(android.R.string.ok)
    awaitUntil { votes().isNotEmpty() }
    awaitIdle()
    assertEquals(1, detailCache[GID]?.tagGroups?.size)
    assertFalse(shows("glasses"))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClearCache() {
    showListed()
    pick(R.string.clear_image_cache)
    awaitText(string(R.string.clear_image_cache_confirm))
    host.capture("compact_clear_cache")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun clearingTheCacheSaysSo() {
    showListed()
    pick(R.string.clear_image_cache)
    awaitText(string(R.string.clear_image_cache_confirm))
    tapText(R.string.clear_all)
    awaitText(string(R.string.image_cache_cleared))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCancelledClearSaysNothing() {
    showListed()
    pick(R.string.clear_image_cache)
    awaitText(string(R.string.clear_image_cache_confirm))
    tapText(android.R.string.cancel)
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
    assertFalse(shows(string(R.string.image_cache_cleared)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun openInOtherAppOpensTheLink() {
    showListed()
    pick(R.string.open_in_other_app)
    val started = shadowOf(app).nextStartedActivity
    assertEquals(DETAIL_URL, started?.dataString)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactExportNeedsTheDownload() {
    showListed()
    pick(R.string.export_as_archive)
    awaitText(string(R.string.download_gallery_first))
    host.capture("compact_download_first")
    tapText(android.R.string.ok)
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
    assertFalse(shows(string(R.string.download_gallery_first)))
    assertNull(shadowOf(activity).peekNextStartedActivityForResult())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anUnfinishedDownloadCannotExport() {
    storeDownload(state = DownloadInfo.STATE_DOWNLOAD)
    showListed()
    pick(R.string.export_as_archive)
    awaitText(string(R.string.download_gallery_first))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun exportWritesTheArchive() {
    storeDownload()
    showListed()
    pick(R.string.export_as_archive)
    val request = awaitDocumentRequest()
    assertEquals(Intent.ACTION_CREATE_DOCUMENT, request.action)
    assertEquals("application/vnd.comicbook+zip", request.type)
    assertEquals("$TITLE.cbz", request.getStringExtra(Intent.EXTRA_TITLE))
    answerDocument(request, Uri.fromFile(exported))
    awaitText(string(R.string.export_as_archive_success))
    // The archive is copied with sendfile, which Robolectric's Os leaves empty: only the document
    // is checked here.
    assertTrue(exported.exists())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedPickerExportsNothing() {
    storeDownload()
    showListed()
    pick(R.string.export_as_archive)
    answerDocument(awaitDocumentRequest(), null)
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
    assertFalse(exported.exists())
    assertFalse(shows(string(R.string.export_as_archive_success)))
    assertFalse(shows(string(R.string.export_as_archive_failed)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedExportRemovesTheDocument() {
    storeDownload(archived = false)
    showListed()
    pick(R.string.export_as_archive)
    exported.writeText("partial")
    answerDocument(awaitDocumentRequest(), Uri.fromFile(exported))
    awaitText(string(R.string.export_as_archive_failed))
    assertFalse(exported.exists())
  }

  // A link to a page.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactReadFrom() {
    showLinked(LINKED_PAGE)
    awaitText(string(R.string.read_from, LINKED_PAGE))
    host.capture("compact_read_from")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun readFromOpensTheReaderAtThePage() {
    showLinked(LINKED_PAGE)
    awaitText(string(R.string.read_from, LINKED_PAGE))
    val read =
      composeRule.onAllNodesWithText(string(R.string.read)).fetchSemanticsNodes().maxBy {
        it.boundsInRoot.top
      }
    tapNode(read)
    awaitUntil { navigator.routes.isNotEmpty() }
    val reader =
      ReaderScreenDestination(ReaderScreenArgs.Gallery(detailCache[GID]!!.galleryInfo, LINKED_PAGE))
    assertEquals(listOf(reader.route), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theFirstPageOffersNoReadFrom() {
    showLinked()
    awaitText(TITLE)
    composeRule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
    awaitIdle()
    assertFalse(shows(string(R.string.read_from, 0)))
    assertTrue(navigator.routes.isEmpty())
  }
}
