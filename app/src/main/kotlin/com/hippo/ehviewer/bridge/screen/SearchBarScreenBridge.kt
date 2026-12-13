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

/** What happened on the search bar, or to an effect Android ran. */
@Serializable
internal enum class SearchBarAction {
  /** A new search bar; the only action without a state. */
  @SerialName("start") START,

  /** The expanded bar's text changed, or the bar expanded with it. */
  @SerialName("textChanged") TEXT_CHANGED,
  @SerialName("suggestionsLoaded") SUGGESTIONS_LOADED,

  /** The suggestion at the request's row was tapped while the field held its text. */
  @SerialName("suggestionTapped") SUGGESTION_TAPPED,

  /** The keyboard's search action, with the field's text. */
  @SerialName("searchSubmitted") SEARCH_SUBMITTED,
  @SerialName("deleteTapped") DELETE_TAPPED,

  /** The user confirmed deleting the recorded search in the request's text. */
  @SerialName("deleteConfirmed") DELETE_CONFIRMED,
}

/** A suggestion the embedding screen provided, as it renders. */
@Serializable
internal data class ProvidedSuggestion(
  val keyword: String,
  val hint: String? = null,
  val canDelete: Boolean = false,
  val canOpenDirectly: Boolean = false,
)

/** A tag the tag index suggested. */
@Serializable internal data class LoadedTag(val tag: String, val hint: String? = null)

/**
 * V1 request. [state] is the opaque state the previous answer gave; [localSearch] is read by
 * [SearchBarAction.START]; [text], [row] and the loaded suggestions by the actions that name them.
 */
@Serializable
internal class SearchBarRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: SearchBarAction,
  val localSearch: Boolean = false,
  val text: String? = null,
  val row: Int? = null,
  val provided: List<ProvidedSuggestion> = emptyList(),
  val history: List<String> = emptyList(),
  val tags: List<LoadedTag> = emptyList(),
)

/** One suggestion row. */
@Serializable
internal data class SearchBarRow(
  val keyword: String,
  val hint: String? = null,
  val canDelete: Boolean = false,
  val canOpenDirectly: Boolean = false,
)

/** What the search bar renders: the suggestions, in order. */
@Serializable internal data class SearchBarView(val rows: List<SearchBarRow> = emptyList())

/** An effect Android runs. */
@Serializable
internal enum class SearchBarEffectKind {
  /** Load the suggestions for the text, with the recorded searches' limit and the tag term. */
  @SerialName("loadSuggestions") LOAD_SUGGESTIONS,

  /** The reported load is shown: keep its provided suggestions, which rows name by index. */
  @SerialName("keepProvided") KEEP_PROVIDED,
  @SerialName("runProvided") RUN_PROVIDED,
  @SerialName("setText") SET_TEXT,
  @SerialName("collapse") COLLAPSE,
  @SerialName("recordSearch") RECORD_SEARCH,
  @SerialName("applySearch") APPLY_SEARCH,
  @SerialName("confirmDelete") CONFIRM_DELETE,
  @SerialName("deleteKeyword") DELETE_KEYWORD,
}

/** One effect: [text] it uses, the provided suggestion's [index], the search [limit] and [term]. */
@Serializable
internal data class SearchBarEffect(
  val kind: SearchBarEffectKind,
  val text: String? = null,
  val index: Int? = null,
  val limit: Int? = null,
  val term: String? = null,
) {
  /** Whether it carries exactly the fields its kind reads. */
  val hasValidShape
    get() =
      when (kind) {
        SearchBarEffectKind.LOAD_SUGGESTIONS -> text != null && index == null && limit != null
        SearchBarEffectKind.RUN_PROVIDED ->
          text == null && index != null && limit == null && term == null
        SearchBarEffectKind.KEEP_PROVIDED,
        SearchBarEffectKind.COLLAPSE ->
          text == null && index == null && limit == null && term == null
        else -> text != null && index == null && limit == null && term == null
      }
}

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class SearchBarPlan(
  @ByteString val state: ByteArray,
  val view: SearchBarView,
  val effects: List<SearchBarEffect>,
)

/** The V1 native call. */
internal typealias SearchBarCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::search_bar` operation. */
internal val nativeSearchBar: SearchBarCall = ::nativeSearchBarScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planSearchBar(
  request: SearchBarRequest,
  nativeCall: SearchBarCall = nativeSearchBar,
): SearchBarPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<SearchBarPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "SearchBarScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "searchBarScreen") {
    "Unexpected search bar contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing search bar payload" }
  require(plan.effects.all { it.hasValidShape }) { "Invalid search bar effect" }
  return plan
}

/** V1 `eh_domain::screen::search_bar` operation. */
private external fun nativeSearchBarScreenV1(request: ByteBuffer, size: Int): ByteArray
