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
import kotlinx.serialization.cbor.ByteString
import kotlinx.serialization.encodeToByteArray

/** What happened on the history screen, or to an effect Android ran. */
@Serializable
internal enum class HistoryScreenAction {
  /** A new screen; the only action without a state. */
  @SerialName("start") START,

  /** Android recreated the screen from its saved state. */
  @SerialName("restore") RESTORE,

  /** The search bar applied the request's keyword, which may be empty. */
  @SerialName("searchApplied") SEARCH_APPLIED,
  @SerialName("clearTapped") CLEAR_TAPPED,
  @SerialName("clearConfirmed") CLEAR_CONFIRMED,

  /** A gallery was swiped away. */
  @SerialName("galleryDismissed") GALLERY_DISMISSED,
}

/**
 * V1 request. [state] is the opaque state the previous answer gave; [keyword] an applied search.
 */
@Serializable
internal class HistoryScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: HistoryScreenAction,
  val keyword: String? = null,
)

/** What an empty list says. */
@Serializable
internal enum class HistoryEmptyHint {
  @SerialName("noHistory") NO_HISTORY,
  @SerialName("noMatch") NO_MATCH,
}

/**
 * What the history screen renders: [search] is the keyword the list searches the history for,
 * absent when it pages the whole history.
 */
@Serializable
internal data class HistoryScreenView(val search: String? = null, val emptyHint: HistoryEmptyHint)

/** An effect Android runs; each acts on what the request named. */
@Serializable
internal enum class HistoryScreenEffect {
  /** Reload the list from the view's search. */
  @SerialName("refreshList") REFRESH_LIST,

  /** Ask whether to clear the history; report [HistoryScreenAction.CLEAR_CONFIRMED] if so. */
  @SerialName("confirmClear") CONFIRM_CLEAR,
  @SerialName("clearHistory") CLEAR_HISTORY,

  /** Delete the swiped gallery from the history. */
  @SerialName("deleteGallery") DELETE_GALLERY,
}

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class HistoryScreenPlan(
  @ByteString val state: ByteArray,
  val view: HistoryScreenView,
  val effects: List<HistoryScreenEffect>,
)

/** The V1 native call. */
internal typealias HistoryScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::history` operation. */
internal val nativeHistoryScreen: HistoryScreenCall = ::nativeHistoryScreenV1

/** Applies one action and validates the answer's envelope and view. */
internal fun planHistoryScreen(
  request: HistoryScreenRequest,
  nativeCall: HistoryScreenCall = nativeHistoryScreen,
): HistoryScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<HistoryScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "HistoryScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "historyScreen") {
    "Unexpected history screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing history screen payload" }
  require(plan.view.search?.isEmpty() != true) { "Invalid history screen view" }
  return plan
}

/** V1 `eh_domain::screen::history` operation. */
private external fun nativeHistoryScreenV1(request: ByteBuffer, size: Int): ByteArray
