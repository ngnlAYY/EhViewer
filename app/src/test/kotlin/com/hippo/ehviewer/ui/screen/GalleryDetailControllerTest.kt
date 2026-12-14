package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryCommentList
import com.ehviewer.core.model.GalleryDetail
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.model.GalleryTagGroup
import com.ehviewer.core.model.TagNamespace
import com.hippo.ehviewer.bridge.screen.GalleryDetailScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.runBlocking
import okio.Path
import okio.Path.Companion.toPath

/** [GalleryDetailFlow] against Rust's recorded answers. */
class GalleryDetailControllerTest {
  private val steps = mutableListOf<String>()

  private val listed = BaseGalleryInfo(gid = 2, token = "bbbbbbbbbb", title = "Listed")
  private val detail = detail(apiUid = 1)
  private val guestDetail = detail(apiUid = -1)
  private val answered = listOf(GalleryTagGroup(TagNamespace.Artist, emptyList()))

  private fun detail(apiUid: Long) =
    GalleryDetail(
      galleryInfo = BaseGalleryInfo(gid = 1, token = "aaaaaaaaaa", title = "Detail"),
      apiUid = apiUid,
      tagGroups = emptyList(),
      comments = GalleryCommentList(emptyList(), false),
      previewList = emptyList(),
    )

  private var cached: GalleryDetail? = null
  private var fetchFails = false
  private var shown: GalleryInfo? = listed
  private var preload = false

  /** The tags the dialog adds; null dismisses it. */
  private var tags: List<String>? = listOf("a:b", "c:d")
  private var voteFails = false
  private var confirmed = true
  private var download: DownloadInfo? = null

  /** The document the picker returns. */
  private var document: Path? = "/documents/detail.cbz".toPath()
  private var exportFails = false
  private var readTaken = true

  private val recorder =
    object : GalleryDetailSteps {
      override fun cachedDetail() = cached

      override suspend fun fetchDetail(): GalleryDetail {
        steps += "fetch"
        if (fetchFails) throw IOException("Offline")
        return detail
      }

      override fun cacheDetail(detail: GalleryDetail) {
        steps += "cache ${detail.gid} ${detail.tagGroups.size}"
      }

      override suspend fun recordHistory(info: GalleryInfo) {
        steps += "history ${info.gid}"
      }

      override val shownInfo
        get() = shown

      override fun showDetail(detail: GalleryDetail) {
        steps += "show ${detail.gid} ${detail.tagGroups.size}"
      }

      override fun showError(error: Throwable) {
        steps += "error ${error.message}"
      }

      override fun clearError() {
        steps += "clear error"
      }

      override val preloadsPreviews
        get() = preload

      override fun preloadPreviews(detail: GalleryDetail, scope: CoroutineScope) {
        steps += "preload ${detail.gid}"
      }

      override fun shareLink() {
        steps += "share"
      }

      override fun rememberLink() {
        steps += "remember link"
      }

      override suspend fun saySignInFirst() {
        steps += "sign in first"
      }

      override suspend fun askTags(): List<String> {
        steps += "ask tags"
        return tags ?: throw CancellationException("Dismissed")
      }

      override suspend fun voteTags(
        detail: GalleryDetail,
        tags: String,
        vote: Int,
      ): List<GalleryTagGroup> {
        steps += "vote ${detail.gid} $tags $vote"
        if (voteFails) throw IOException("Vote refused")
        return answered
      }

      override suspend fun withTags(detail: GalleryDetail, tags: List<GalleryTagGroup>) =
        detail.copy(tagGroups = tags)

      override fun sayVoted() {
        steps += "voted"
      }

      override fun sayVoteFailed(error: Throwable) {
        steps += "vote failed ${error.message}"
      }

      override fun forgetCached() {
        steps += "forget"
      }

      override fun showListed() {
        steps += "listed"
      }

      override suspend fun confirmClear() {
        steps += "confirm clear"
        if (!confirmed) throw CancellationException("Dismissed")
      }

      override fun clearCache(detail: GalleryDetail) {
        steps += "clear cache ${detail.gid}"
      }

      override suspend fun sayCleared() {
        steps += "cleared"
      }

      override fun openBrowser() {
        steps += "browser"
      }

      override fun download() = download

      override suspend fun sayDownloadFirst() {
        steps += "download first"
      }

      override fun exportedInfo(): GalleryInfo = listed

      override suspend fun askDocument(info: GalleryInfo): Path? {
        steps += "ask document ${info.gid}"
        return document
      }

      override suspend fun exportArchive(
        info: GalleryInfo,
        dirname: String,
        document: Path,
      ): Boolean {
        steps += "export ${info.gid} $dirname $document"
        return exportFails
      }

      override fun deleteDocument(document: Path) {
        steps += "delete $document"
      }

      override suspend fun sayExported() {
        steps += "exported"
      }

      override suspend fun sayExportFailed() {
        steps += "export failed"
      }

      override suspend fun offerReadFrom(page: Int): Boolean {
        steps += "offer $page"
        return readTaken
      }

      override fun openReader(info: GalleryInfo, page: Int) {
        steps += "reader ${info.gid} $page"
      }
    }

  private val flow = GalleryDetailFlow(recorder, GalleryDetailScreenWire::nativeCall)

  private fun finished(dirname: String?) =
    DownloadInfo(listed.asEntity(), dirname).apply { state = DownloadInfo.STATE_FINISH }

  @Test
  fun aCachedPageIsRecordedAndShownWithoutAFetch() = runBlocking {
    cached = detail
    flow.load(shown = false, failed = false)
    assertEquals(listOf("history 1", "show 1 0"), steps)
  }

  @Test
  fun aFetchedPageIsCachedRecordedAndShown() = runBlocking {
    flow.load(shown = false, failed = false)
    assertEquals(listOf("fetch", "cache 1 0", "history 1", "show 1 0"), steps)
  }

  @Test
  fun aFailedLoadRecordsTheListedGalleryAndShowsTheError() = runBlocking {
    fetchFails = true
    flow.load(shown = false, failed = false)
    shown = null
    flow.load(shown = false, failed = false)
    assertEquals(listOf("fetch", "history 2", "error Offline", "fetch", "error Offline"), steps)
  }

  @Test
  fun nothingLoadsWhileADetailOrAnErrorShows() = runBlocking {
    flow.load(shown = false, failed = true)
    cached = detail
    flow.load(shown = true, failed = false)
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aShownDetailPreloadsItsPreviewsOnlyWhenTheSettingAsks() {
    val scope = CoroutineScope(Job())
    flow.detailShown(detail, scope)
    preload = true
    flow.detailShown(detail, scope)
    assertEquals(listOf("preload 1"), steps)
  }

  @Test
  fun theErrorShareRefreshAndBrowserNeedNothingButTheScreen() {
    flow.retry()
    flow.share()
    flow.refresh()
    flow.openBrowser()
    assertEquals(
      listOf("clear error", "share", "remember link", "forget", "listed", "clear error", "browser"),
      steps,
    )
  }

  @Test
  fun addedTagsAreVotedUpTogetherAndTheAnsweredTagsShow() = runBlocking {
    flow.addTag(detail)
    assertEquals(
      listOf("ask tags", "vote 1 a:b,c:d 1", "cache 1 1", "show 1 1", "voted"),
      steps,
    )
  }

  @Test
  fun addingATagNeedsThePageAndASignedInUser() = runBlocking {
    flow.addTag(null)
    flow.addTag(guestDetail)
    tags = emptyList()
    flow.addTag(detail)
    assertEquals(listOf("sign in first", "ask tags"), steps)
  }

  @Test
  fun aDismissedTagDialogVotesNothing() {
    tags = null
    assertFailsWith<CancellationException> { runBlocking { flow.addTag(detail) } }
    assertEquals(listOf("ask tags"), steps)
  }

  @Test
  fun aFailedVoteSaysWhyAndKeepsTheTags() = runBlocking {
    voteFails = true
    flow.vote(detail, "a:b", -1)
    assertEquals(listOf("vote 1 a:b -1", "vote failed Vote refused"), steps)
  }

  @Test
  fun clearingTheCacheNeedsThePageAndAConfirmation() = runBlocking {
    flow.clearCache(null)
    flow.clearCache(detail)
    assertEquals(listOf("confirm clear", "clear cache 1", "cleared"), steps)
  }

  @Test
  fun aCancelledClearClearsNothing() {
    confirmed = false
    assertFailsWith<CancellationException> { runBlocking { flow.clearCache(detail) } }
    assertEquals(listOf("confirm clear"), steps)
  }

  @Test
  fun anExportNeedsAFinishedDownload() = runBlocking {
    flow.export()
    download = DownloadInfo(listed.asEntity(), "dir")
    flow.export()
    assertEquals(listOf("download first", "download first"), steps)
  }

  @Test
  fun anExportWritesThePickedDocumentAndSaysSo() = runBlocking {
    download = finished("dir")
    flow.export()
    assertEquals(
      listOf("ask document 2", "export 2 dir /documents/detail.cbz", "exported"),
      steps,
    )
  }

  @Test
  fun aFailedExportRemovesTheDocument() = runBlocking {
    download = finished("dir")
    exportFails = true
    flow.export()
    assertEquals(
      listOf(
        "ask document 2",
        "export 2 dir /documents/detail.cbz",
        "delete /documents/detail.cbz",
        "export failed",
      ),
      steps,
    )
  }

  @Test
  fun anExportNeedsADocumentAndTheDownloadsDirectory() = runBlocking {
    download = finished("dir")
    document = null
    flow.export()
    download = finished(null)
    document = "/documents/detail.cbz".toPath()
    flow.export()
    assertEquals(listOf("ask document 2", "ask document 2"), steps)
  }

  @Test
  fun aLinkToAPageOffersToReadFromIt() = runBlocking {
    flow.contentShown(listed, 0)
    flow.contentShown(listed, 3)
    readTaken = false
    flow.contentShown(listed, 3)
    assertEquals(listOf("offer 3", "reader 2 3", "offer 3"), steps)
  }
}
