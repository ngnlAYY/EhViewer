package com.hippo.ehviewer.ui.screen

import android.Manifest
import android.app.Application
import android.content.Intent
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.client.EhFilter
import com.hippo.ehviewer.client.EhFilter.forget
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.download.DownloadService
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.ui.destinations.ReaderScreenDestination
import com.hippo.ehviewer.ui.reader.ReaderScreenArgs
import io.ktor.client.request.HttpRequestData
import io.ktor.http.content.OutgoingContent
import kotlin.concurrent.thread
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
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

private const val SCREENSHOTS = "src/test/screenshots/gallery_detail_body"

/** The gallery the sample page describes. */
private const val GID = 4_000_001L
private const val TOKEN = "c0ffee1234"
private const val DETAIL_PATH = "/g/$GID/$TOKEN"

/** The title, uploader and rating the sample page gives the gallery. */
private const val TITLE = "Commented gallery"
private const val UPLOADER = "alice"
private const val RATING_SHOWN = "(4.50, 10)"

/** The site's answer to a rating: the gallery's new average and count. */
private const val RATED = "{\"rating_avg\":3.5,\"rating_cnt\":11}"
private const val RATING_ANSWERED = "(3.50, 11)"

/** The page reading stopped at, counted from 0. */
private const val READ_PAGE = 4

/** How long a test waits for the site, the database or a dialog. */
private const val WAIT_MILLIS = 5_000L

/** Longer than the dialogs' animations. */
private const val MENU_MILLIS = 1_000L

/** The gallery as a list shows it, before its page loads, in [category] and by [uploader]. */
private fun listed(category: Int = EhUtils.DOUJINSHI, uploader: String = UPLOADER) =
  BaseGalleryInfo(
    gid = GID,
    token = TOKEN,
    thumbKey = "c0/ff/c0ffee1234-4000001-250-350-jpg_250.jpg",
    title = "Listed sample gallery",
    category = category,
    posted = "2020-03-01 08:00",
    uploader = uploader,
    rating = 4.5f,
    pages = 12,
  )

private val LISTED = listed()

/** The comment block the sample page leaves out: the site's header and one comment. */
private const val COMMENTS =
  "<div id=\"chd\"><a id=\"postnewcomment\">Post New Comment</a></div>" +
    "<div class=\"c1\"><div class=\"c3\">Posted on 01 March 2020, 09:00 by: <a>alice</a></div>" +
    "<div class=\"c6\" id=\"comment_0\">Thanks for reading.</div></div>"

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
 * Screenshot and interaction gate for the gallery detail body's buttons, chips and rating
 * ([GalleryDetailContent], ADR 0009: render-only refactors keep pixels and interactions): read and
 * download, the category and uploader chips, filtering the uploader, the information sheet and
 * rating the gallery.
 *
 * The baselines were recorded before these steps move to Rust. [FakeSite] answers the gallery's
 * page and the rating; the page is parsed by the app's own engine. The download service is
 * Robolectric's, which records what it was asked. Each test puts back the cache, the history, the
 * read progress, the download and the filters it touched.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryDetailBodyScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** Which of the site's answers fail, as if the connection dropped. */
  private var detailDown = false
  private var apiDown = false

  /** Whether the site serves the page to a guest. */
  private var guest = false

  private val site = FakeSite { request ->
    when {
      request.isApi() -> RATED.takeUnless { apiDown }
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

  private val app
    get() = ApplicationProvider.getApplicationContext<Application>()

  /** The download manager starts off the main thread; the app grants notifications. */
  @Before
  fun startDownloads() {
    thread { DownloadManager.hashCode() }.join()
    shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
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
        EhDB.clearProgressInfo()
        if (DownloadManager.containDownloadInfo(GID)) DownloadManager.deleteDownload(GID)
        for (filter in EhFilter.filters.await().toList()) {
          val done = CompletableDeferred<Unit>()
          filter.forget { done.complete(Unit) }
          done.await()
        }
      }
    }
    while (worker.isAlive) {
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
  }

  // Hosts.

  private fun show(info: BaseGalleryInfo = LISTED) {
    host.show { GalleryDetailScreen(GalleryInfoArgs(info), navigator) }
  }

  /** Shows the gallery as a list opens it, and waits for its page. */
  private fun showLoaded() {
    show()
    awaitText(TITLE)
  }

  /** Shows [info] as a list opens it, with the page failing to load. */
  private fun showFailed(info: BaseGalleryInfo = LISTED) {
    detailDown = true
    show(info)
    awaitText("No page for", substring = true)
  }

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

  private fun showsDialog() = composeRule.onAllNodes(isDialog()).fetchSemanticsNodes().isNotEmpty()

  private fun string(id: Int, vararg args: Any): String = composeRule.activity.getString(id, *args)

  // Taps.

  private fun tap(text: String, substring: Boolean = false) {
    composeRule.onNodeWithText(text, substring = substring).performClick()
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  /**
   * Taps the end of the chip labelled [text]: the middle of the uploader chip is in its block
   * icon's touch target.
   */
  private fun tapChipEnd(text: String) {
    composeRule.onNodeWithText(text).performTouchInput { click(Offset(width - 8f, height / 2f)) }
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  private fun tapNode(node: SemanticsNode) {
    composeRule
      .onNode(androidx.compose.ui.test.SemanticsMatcher("node ${node.id}") { it.id == node.id })
      .performClick()
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  /** The button labelled [text] lowest on screen, past the snackbar's and the header's. */
  private fun lowest(text: String) =
    composeRule.onAllNodesWithText(text).fetchSemanticsNodes().maxBy { it.boundsInRoot.top }

  /** The uploader chip's icon, which blocks the uploader. */
  private fun blockIcon(uploader: String): SemanticsNode {
    val chip =
      composeRule
        .onAllNodes(hasClickAction())
        .fetchSemanticsNodes()
        .filter { node ->
          composeRule.onAllNodesWithText(uploader).fetchSemanticsNodes().any {
            node.boundsInRoot.contains(it.boundsInRoot.center)
          }
        }
        .minBy { it.boundsInRoot.width }
        .boundsInRoot
    return composeRule.onAllNodes(hasClickAction()).fetchSemanticsNodes().single { node ->
      val bounds = node.boundsInRoot
      bounds.left >= chip.left &&
        bounds.right <= chip.right &&
        bounds.top >= chip.top &&
        bounds.bottom <= chip.bottom &&
        bounds.width < chip.width / 2
    }
  }

  private fun tapBlockIcon(uploader: String = UPLOADER) = tapNode(blockIcon(uploader))

  private fun tapDialogButton(id: Int) {
    composeRule
      .onNode(hasAnyAncestor(isDialog()) and hasClickAction() and hasText(string(id)))
      .performClick()
    composeRule.mainClock.advanceTimeBy(MENU_MILLIS)
    awaitIdle()
  }

  private fun hasText(text: String) = androidx.compose.ui.test.hasText(text)

  // The store and the site.

  private fun storeDownload() = runBlocking {
    val info = DownloadInfo(LISTED.asEntity(), null).apply { state = DownloadInfo.STATE_FINISH }
    EhDB.putDownloadInfo(info)
    DownloadManager.adoptImported(emptyList(), listOf(info))
  }

  /** Stores the page reading stopped at; the progress needs the gallery stored. */
  private fun storeReadProgress() = runBlocking {
    EhDB.putGalleryInfo(LISTED.asEntity())
    EhDB.putReadProgress(GID, READ_PAGE)
  }

  private fun ratings() = site.requests.filter { it.isApi() }

  private fun startedServices(): List<Intent> {
    val application = shadowOf(app)
    return generateSequence { application.nextStartedService }.toList()
  }

  private fun filters() = runBlocking { EhFilter.filters.await().map { it.mode to it.text } }

  private fun reader(info: BaseGalleryInfo, page: Int) =
    ReaderScreenDestination(ReaderScreenArgs.Gallery(info, page)).route

  private fun list(builder: ListUrlBuilder) =
    com.hippo.ehviewer.ui.destinations.GalleryListScreenDestination(builder).route

  // Read and download.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactReadProgress() {
    storeReadProgress()
    showLoaded()
    awaitText(string(R.string.read_from, READ_PAGE + 1))
    host.capture("compact_read_progress")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun readOpensTheReaderWhereReadingStopped() {
    storeReadProgress()
    showLoaded()
    awaitText(string(R.string.read_from, READ_PAGE + 1))
    tap(string(R.string.read_from, READ_PAGE + 1))
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(listOf(reader(detailCache[GID]!!.galleryInfo, READ_PAGE)), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun readWaitsForThePage() {
    showFailed()
    tap(string(R.string.read))
    assertTrue(navigator.routes.isEmpty())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDownloadReadsBeforeThePageLoads() {
    storeDownload()
    showFailed()
    awaitText(string(R.string.download_state_downloaded))
    tap(string(R.string.read))
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(listOf(reader(LISTED, 0)), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theDownloadButtonStartsTheDownload() {
    showLoaded()
    tap(string(R.string.download))
    val application = shadowOf(app)
    awaitUntil { application.peekNextStartedService() != null }
    val started = startedServices()
    assertEquals(listOf(DownloadService.ACTION_START), started.map { it.action })
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRemoveDownload() {
    storeDownload()
    showLoaded()
    tap(string(R.string.download_state_downloaded))
    awaitUntil { showsDialog() }
    host.capture("compact_remove_download")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theDownloadButtonWaitsForThePage() {
    showFailed()
    tap(string(R.string.download))
    assertFalse(showsDialog())
    assertTrue(startedServices().isEmpty())
    assertFalse(runBlocking { DownloadManager.containDownloadInfo(GID) })
  }

  // The chips.

  @Test
  @Config(qualifiers = COMPACT)
  fun theCategoryChipListsTheCategory() {
    showLoaded()
    tap(EhUtils.getCategory(EhUtils.DOUJINSHI).uppercase())
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(listOf(list(ListUrlBuilder(category = EhUtils.DOUJINSHI))), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theUploaderChipListsTheUploadersGalleries() {
    showLoaded()
    tapChipEnd(UPLOADER)
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(
      listOf(list(ListUrlBuilder(mode = ListUrlBuilder.MODE_UPLOADER, keyword = UPLOADER))),
      navigator.routes,
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPrivateGalleryAndADisownedUploaderListNothing() {
    val disowned = "(Disowned)"
    showFailed(listed(EhUtils.PRIVATE, disowned))
    tap(EhUtils.getCategory(EhUtils.PRIVATE).uppercase())
    tapChipEnd(disowned)
    tapBlockIcon(disowned)
    assertTrue(navigator.routes.isEmpty())
    assertFalse(showsDialog())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFilterUploader() {
    showLoaded()
    tapBlockIcon()
    awaitText(string(R.string.filter_the_uploader, UPLOADER))
    host.capture("compact_filter_uploader")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun filteringTheUploaderAddsTheFilter() {
    showLoaded()
    tapBlockIcon()
    awaitText(string(R.string.filter_the_uploader, UPLOADER))
    tapDialogButton(android.R.string.ok)
    awaitText(string(R.string.filter_added))
    assertEquals(listOf(FilterMode.UPLOADER to UPLOADER), filters())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCancelledUploaderFilterAddsNothing() {
    showLoaded()
    tapBlockIcon()
    awaitText(string(R.string.filter_the_uploader, UPLOADER))
    tapDialogButton(android.R.string.cancel)
    assertFalse(shows(string(R.string.filter_added)))
    assertEquals(emptyList(), filters())
  }

  // The information sheet.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInfoSheet() {
    showLoaded()
    tap(string(R.string.favored_times, detailCache[GID]!!.favoriteCount))
    awaitUntil { showsDialog() }
    host.capture("compact_info_sheet")
  }

  // Rating.

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRateDialog() {
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.rate))
    host.capture("compact_rate_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRated() {
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.rate))
    tapDialogButton(android.R.string.ok)
    awaitText(string(R.string.rate_successfully))
    awaitText(RATING_ANSWERED, substring = true)
    host.capture("compact_rated")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun ratingSendsTheChosenRating() {
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.rate))
    tapDialogButton(android.R.string.ok)
    awaitText(string(R.string.rate_successfully))
    val fields = ratings().single().fields()
    assertEquals("rategallery", fields.getValue("method").jsonPrimitive.content)
    assertEquals(9, fields.getValue("rating").jsonPrimitive.int)
    assertEquals(3.5f, detailCache[GID]!!.rating)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedRatingSaysSo() {
    apiDown = true
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.rate))
    tapDialogButton(android.R.string.ok)
    awaitText(string(R.string.rate_failed))
    assertTrue(shows(RATING_SHOWN, substring = true))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aGuestIsAskedToSignInBeforeRating() {
    guest = true
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.sign_in_first))
    assertFalse(showsDialog())
    assertTrue(ratings().isEmpty())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedRatingSendsNothing() {
    showLoaded()
    tap(RATING_SHOWN, substring = true)
    awaitText(string(R.string.rate))
    tapDialogButton(android.R.string.cancel)
    assertFalse(showsDialog())
    assertTrue(ratings().isEmpty())
    assertTrue(shows(RATING_SHOWN, substring = true))
  }
}
