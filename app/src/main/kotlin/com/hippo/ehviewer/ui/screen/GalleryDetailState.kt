package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.model.GalleryDetail
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.model.GalleryTagGroup
import com.hippo.ehviewer.bridge.screen.DetailAction
import com.hippo.ehviewer.bridge.screen.DetailEffect
import com.hippo.ehviewer.bridge.screen.DetailRequest
import com.hippo.ehviewer.bridge.screen.GalleryDetailCall
import com.hippo.ehviewer.bridge.screen.nativeGalleryDetail
import com.hippo.ehviewer.bridge.screen.planGalleryDetail
import kotlinx.coroutines.CoroutineScope
import moe.tarsin.coroutines.runSuspendCatching
import okio.Path

/**
 * What the gallery detail screen's load and toolbar run on Android (ADR 0011: Rust decides, the
 * platform runs). A dismissed dialog cancels the step that showed it.
 */
internal interface GalleryDetailSteps {
  /** The cached page of the gallery, if any. */
  fun cachedDetail(): GalleryDetail?

  /** Fetches the gallery's page; throws when the load fails. */
  suspend fun fetchDetail(): GalleryDetail

  fun cacheDetail(detail: GalleryDetail)

  suspend fun recordHistory(info: GalleryInfo)

  /** What the screen shows: the page, the gallery the list gave, or nothing yet. */
  val shownInfo: GalleryInfo?

  fun showDetail(detail: GalleryDetail)

  fun showError(error: Throwable)

  fun clearError()

  /** Whether the setting preloads previews. */
  val preloadsPreviews: Boolean

  /** Preloads [detail]'s previews in [scope]. */
  fun preloadPreviews(detail: GalleryDetail, scope: CoroutineScope)

  fun shareLink()

  fun rememberLink()

  suspend fun saySignInFirst()

  /** Asks for tags; the ones added. */
  suspend fun askTags(): List<String>

  /** Votes [tags] with [vote]; the tags the site answers. Throws when the vote fails. */
  suspend fun voteTags(detail: GalleryDetail, tags: String, vote: Int): List<GalleryTagGroup>

  /** [detail] with [tags]. */
  suspend fun withTags(detail: GalleryDetail, tags: List<GalleryTagGroup>): GalleryDetail

  fun sayVoted()

  fun sayVoteFailed(error: Throwable)

  fun forgetCached()

  /** Shows the gallery the list gave instead of the page. */
  fun showListed()

  suspend fun confirmClear()

  fun clearCache(detail: GalleryDetail)

  suspend fun sayCleared()

  fun openBrowser()

  /** The gallery's download, if any. */
  fun download(): DownloadInfo?

  suspend fun sayDownloadFirst()

  /** The gallery an export writes. */
  fun exportedInfo(): GalleryInfo

  /** Asks for a document to export [info] to; the one chosen, or null. */
  suspend fun askDocument(info: GalleryInfo): Path?

  /** Writes [info]'s archive in [dirname] to [document]; whether it failed. */
  suspend fun exportArchive(info: GalleryInfo, dirname: String, document: Path): Boolean

  fun deleteDocument(document: Path)

  suspend fun sayExported()

  suspend fun sayExportFailed()

  /** Offers to read from [page]; whether the offer was taken. */
  suspend fun offerReadFrom(page: Int): Boolean

  fun openReader(info: GalleryInfo, page: Int)
}

/**
 * The gallery detail screen's load and toolbar. Their steps live in Rust
 * (`eh_domain::screen::gallery_detail`, ADR 0009); this runs the effects Rust asks for with
 * [steps], and reports what they found.
 */
internal class GalleryDetailFlow(
  private val steps: GalleryDetailSteps,
  private val call: GalleryDetailCall = nativeGalleryDetail,
) {
  private fun plan(request: DetailRequest) = planGalleryDetail(request, call)

  private fun unexpected(effect: DetailEffect): Nothing =
    error("Unexpected gallery detail effect $effect")

  /** Loads the page unless the screen shows a detail ([shown]) or an error ([failed]). */
  suspend fun load(shown: Boolean, failed: Boolean) {
    val cached = steps.cachedDetail()
    val request =
      DetailRequest(
        action = DetailAction.LOAD_ASKED,
        shown = shown,
        failed = failed,
        cached = cached != null,
      )
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.RECORD_HISTORY -> steps.recordHistory(checkNotNull(cached))
        DetailEffect.SHOW_DETAIL -> steps.showDetail(checkNotNull(cached))
        DetailEffect.FETCH_DETAIL -> fetch()
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun fetch() {
    val fetched = runSuspendCatching { steps.fetchDetail() }
    val listed = steps.shownInfo
    val request =
      DetailRequest(
        action = DetailAction.DETAIL_FETCHED,
        failed = fetched.isFailure,
        listed = fetched.isFailure && listed != null,
      )
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.CACHE_DETAIL -> steps.cacheDetail(fetched.getOrThrow())
        DetailEffect.RECORD_HISTORY -> steps.recordHistory(fetched.getOrThrow())
        DetailEffect.SHOW_DETAIL -> steps.showDetail(fetched.getOrThrow())
        DetailEffect.RECORD_LISTED -> steps.recordHistory(checkNotNull(listed))
        DetailEffect.SHOW_ERROR -> steps.showError(checkNotNull(fetched.exceptionOrNull()))
        else -> unexpected(effect)
      }
    }
  }

  /** [detail] shows: preloads its previews in [scope] when the setting asks for it. */
  fun detailShown(detail: GalleryDetail, scope: CoroutineScope) {
    val request =
      DetailRequest(action = DetailAction.DETAIL_SHOWN, preload = steps.preloadsPreviews)
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.PRELOAD_PREVIEWS -> steps.preloadPreviews(detail, scope)
        else -> unexpected(effect)
      }
    }
  }

  /** The error was tapped. */
  fun retry() = simple(DetailAction.RETRY_TAPPED)

  fun share() = simple(DetailAction.SHARE_PICKED)

  fun refresh() = simple(DetailAction.REFRESH_PICKED)

  fun openBrowser() = simple(DetailAction.BROWSER_PICKED)

  /** Runs an action whose effects need nothing but the screen. */
  private fun simple(action: DetailAction) {
    for (effect in plan(DetailRequest(action = action))) {
      when (effect) {
        DetailEffect.CLEAR_ERROR -> steps.clearError()
        DetailEffect.SHARE_LINK -> steps.shareLink()
        DetailEffect.REMEMBER_LINK -> steps.rememberLink()
        DetailEffect.FORGET_CACHED -> steps.forgetCached()
        DetailEffect.SHOW_LISTED -> steps.showListed()
        DetailEffect.OPEN_BROWSER -> steps.openBrowser()
        else -> unexpected(effect)
      }
    }
  }

  /** Add tag was picked on [detail], or before the page loaded. */
  suspend fun addTag(detail: GalleryDetail?) {
    val request =
      DetailRequest(
        action = DetailAction.ADD_TAG_PICKED,
        loaded = detail != null,
        guest = detail != null && detail.apiUid < 0,
      )
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.SAY_SIGN_IN_FIRST -> steps.saySignInFirst()
        DetailEffect.ASK_TAGS -> tagsChosen(checkNotNull(detail), steps.askTags())
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun tagsChosen(detail: GalleryDetail, tags: List<String>) {
    val request = DetailRequest(action = DetailAction.TAGS_CHOSEN, empty = tags.isEmpty())
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.VOTE_TAGS -> vote(detail, tags.joinToString(","), 1)
        else -> unexpected(effect)
      }
    }
  }

  /** Votes [tags] on [detail] with [vote]; the tag actions vote through this too. */
  suspend fun vote(detail: GalleryDetail, tags: String, vote: Int) {
    val voted = runSuspendCatching { steps.voteTags(detail, tags, vote) }
    val updated = voted.getOrNull()?.let { steps.withTags(detail, it) }
    val request = DetailRequest(action = DetailAction.TAGS_VOTED, failed = voted.isFailure)
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.CACHE_DETAIL -> steps.cacheDetail(checkNotNull(updated))
        DetailEffect.SHOW_DETAIL -> steps.showDetail(checkNotNull(updated))
        DetailEffect.SAY_VOTED -> steps.sayVoted()
        DetailEffect.SAY_VOTE_FAILED -> steps.sayVoteFailed(checkNotNull(voted.exceptionOrNull()))
        else -> unexpected(effect)
      }
    }
  }

  /** Clear image cache was picked on [detail], or before the page loaded. */
  suspend fun clearCache(detail: GalleryDetail?) {
    val request = DetailRequest(action = DetailAction.CLEAR_CACHE_PICKED, loaded = detail != null)
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.CONFIRM_CLEAR -> {
          steps.confirmClear()
          cleared(checkNotNull(detail))
        }
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun cleared(detail: GalleryDetail) {
    for (effect in plan(DetailRequest(action = DetailAction.CLEAR_CONFIRMED))) {
      when (effect) {
        DetailEffect.CLEAR_CACHE -> steps.clearCache(detail)
        DetailEffect.SAY_CLEARED -> steps.sayCleared()
        else -> unexpected(effect)
      }
    }
  }

  /** Export as archive was picked. */
  suspend fun export() {
    val download = steps.download()
    val request =
      DetailRequest(
        action = DetailAction.EXPORT_PICKED,
        finished = download?.state == DownloadInfo.STATE_FINISH,
      )
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.SAY_DOWNLOAD_FIRST -> steps.sayDownloadFirst()
        DetailEffect.ASK_DOCUMENT -> {
          val info = steps.exportedInfo()
          documentPicked(checkNotNull(download), info, steps.askDocument(info))
        }
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun documentPicked(download: DownloadInfo, info: GalleryInfo, document: Path?) {
    val dirname = download.dirname
    val request =
      DetailRequest(
        action = DetailAction.DOCUMENT_PICKED,
        chosen = document != null,
        dirname = dirname != null,
      )
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.EXPORT_ARCHIVE -> {
          val target = checkNotNull(document)
          exported(target, steps.exportArchive(info, checkNotNull(dirname), target))
        }
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun exported(document: Path, failed: Boolean) {
    for (effect in plan(DetailRequest(action = DetailAction.EXPORT_FINISHED, failed = failed))) {
      when (effect) {
        DetailEffect.SAY_EXPORTED -> steps.sayExported()
        DetailEffect.DELETE_DOCUMENT -> steps.deleteDocument(document)
        DetailEffect.SAY_EXPORT_FAILED -> steps.sayExportFailed()
        else -> unexpected(effect)
      }
    }
  }

  /**
   * The gallery shows as [info]; [page] is the page a link opened the screen at, 0 when it did not.
   */
  suspend fun contentShown(info: GalleryInfo, page: Int) {
    val request = DetailRequest(action = DetailAction.CONTENT_SHOWN, linked = page != 0)
    for (effect in plan(request)) {
      when (effect) {
        DetailEffect.OFFER_READ_FROM -> readFrom(info, page, steps.offerReadFrom(page))
        else -> unexpected(effect)
      }
    }
  }

  private fun readFrom(info: GalleryInfo, page: Int, read: Boolean) {
    for (effect in plan(DetailRequest(action = DetailAction.READ_FROM_ANSWERED, read = read))) {
      when (effect) {
        DetailEffect.OPEN_READER -> steps.openReader(info, page)
        else -> unexpected(effect)
      }
    }
  }
}
