@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** What happened on the gallery detail screen, or what an effect Android ran found. */
@Serializable
internal enum class DetailAction {
  /** The screen may need its page. */
  @SerialName("loadAsked") LOAD_ASKED,

  /** The page was fetched. */
  @SerialName("detailFetched") DETAIL_FETCHED,

  /** A detail is shown. */
  @SerialName("detailShown") DETAIL_SHOWN,

  /** The error was tapped. */
  @SerialName("retryTapped") RETRY_TAPPED,

  /** Share was picked. */
  @SerialName("sharePicked") SHARE_PICKED,

  /** Add tag was picked. */
  @SerialName("addTagPicked") ADD_TAG_PICKED,

  /** The tags dialog was confirmed. */
  @SerialName("tagsChosen") TAGS_CHOSEN,

  /** The tag vote ran. */
  @SerialName("tagsVoted") TAGS_VOTED,

  /** Refresh was picked. */
  @SerialName("refreshPicked") REFRESH_PICKED,

  /** Clear image cache was picked. */
  @SerialName("clearCachePicked") CLEAR_CACHE_PICKED,

  /** Clearing the cache was confirmed. */
  @SerialName("clearConfirmed") CLEAR_CONFIRMED,

  /** Open with other app was picked. */
  @SerialName("browserPicked") BROWSER_PICKED,

  /** Export as archive was picked. */
  @SerialName("exportPicked") EXPORT_PICKED,

  /** The document picker closed. */
  @SerialName("documentPicked") DOCUMENT_PICKED,

  /** The export ran. */
  @SerialName("exportFinished") EXPORT_FINISHED,

  /** The gallery shows. */
  @SerialName("contentShown") CONTENT_SHOWN,

  /** The offer to read from the linked page closed. */
  @SerialName("readFromAnswered") READ_FROM_ANSWERED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class DetailRequest(
  @EncodeDefault val version: Int = 1,
  val action: DetailAction,
  val shown: Boolean = false,
  val cached: Boolean = false,
  val failed: Boolean = false,
  val listed: Boolean = false,
  val preload: Boolean = false,
  val loaded: Boolean = false,
  val guest: Boolean = false,
  val empty: Boolean = false,
  val finished: Boolean = false,
  val chosen: Boolean = false,
  val dirname: Boolean = false,
  val linked: Boolean = false,
  val read: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class DetailEffect {
  /** Fetch the gallery's page; report [DetailAction.DETAIL_FETCHED]. */
  @SerialName("fetchDetail") FETCH_DETAIL,

  /** Cache the page fetched or voted. */
  @SerialName("cacheDetail") CACHE_DETAIL,

  /** Record the page in the history. */
  @SerialName("recordHistory") RECORD_HISTORY,

  /** Record the gallery the list gave in the history. */
  @SerialName("recordListed") RECORD_LISTED,

  /** Show the page. */
  @SerialName("showDetail") SHOW_DETAIL,

  /** Show the error the load gave. */
  @SerialName("showError") SHOW_ERROR,

  /** Preload the page's previews. */
  @SerialName("preloadPreviews") PRELOAD_PREVIEWS,

  /** Clear the error. */
  @SerialName("clearError") CLEAR_ERROR,

  /** Share the gallery's link. */
  @SerialName("shareLink") SHARE_LINK,

  /** Remember the link, so the clipboard check does not offer it. */
  @SerialName("rememberLink") REMEMBER_LINK,

  /** Say to sign in first. */
  @SerialName("saySignInFirst") SAY_SIGN_IN_FIRST,

  /** Ask for tags; report [DetailAction.TAGS_CHOSEN]. */
  @SerialName("askTags") ASK_TAGS,

  /** Vote the tags up; report [DetailAction.TAGS_VOTED]. */
  @SerialName("voteTags") VOTE_TAGS,

  /** Say the vote worked. */
  @SerialName("sayVoted") SAY_VOTED,

  /** Say why the vote failed. */
  @SerialName("sayVoteFailed") SAY_VOTE_FAILED,

  /** Forget the cached page. */
  @SerialName("forgetCached") FORGET_CACHED,

  /** Show the gallery the list gave. */
  @SerialName("showListed") SHOW_LISTED,

  /** Ask to confirm clearing the image cache; report [DetailAction.CLEAR_CONFIRMED]. */
  @SerialName("confirmClear") CONFIRM_CLEAR,

  /** Clear the gallery's image cache. */
  @SerialName("clearCache") CLEAR_CACHE,

  /** Say the cache was cleared. */
  @SerialName("sayCleared") SAY_CLEARED,

  /** Open the link in another app. */
  @SerialName("openBrowser") OPEN_BROWSER,

  /** Say to download the gallery first. */
  @SerialName("sayDownloadFirst") SAY_DOWNLOAD_FIRST,

  /** Ask for a document to export to; report [DetailAction.DOCUMENT_PICKED]. */
  @SerialName("askDocument") ASK_DOCUMENT,

  /** Write the archive to the document; report [DetailAction.EXPORT_FINISHED]. */
  @SerialName("exportArchive") EXPORT_ARCHIVE,

  /** Say the archive was exported. */
  @SerialName("sayExported") SAY_EXPORTED,

  /** Remove the document. */
  @SerialName("deleteDocument") DELETE_DOCUMENT,

  /** Say the export failed. */
  @SerialName("sayExportFailed") SAY_EXPORT_FAILED,

  /** Offer to read from the linked page; report [DetailAction.READ_FROM_ANSWERED]. */
  @SerialName("offerReadFrom") OFFER_READ_FROM,

  /** Open the reader at the linked page. */
  @SerialName("openReader") OPEN_READER,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class DetailPlan(val effects: List<DetailEffect>)

/** The V1 native call. */
internal typealias GalleryDetailCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::gallery_detail` operation. */
internal val nativeGalleryDetail: GalleryDetailCall = ::nativeGalleryDetailScreenV1

/** Plans one step and validates the answer's envelope and effects. */
internal fun planGalleryDetail(
  request: DetailRequest,
  nativeCall: GalleryDetailCall = nativeGalleryDetail,
): List<DetailEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<DetailPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "GalleryDetailScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "galleryDetailScreen") {
    "Unexpected gallery detail contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing gallery detail payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated gallery detail effect" }
  return effects
}

/** V1 `eh_domain::screen::gallery_detail` operation. */
private external fun nativeGalleryDetailScreenV1(request: ByteBuffer, size: Int): ByteArray
