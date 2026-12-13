@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.ehviewer.core.database.model.FilterMode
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

/** What a filter matches, in the order the screen groups them. */
@Serializable
internal enum class FilterScreenMode(val mode: FilterMode) {
  @SerialName("title") TITLE(FilterMode.TITLE),
  @SerialName("uploader") UPLOADER(FilterMode.UPLOADER),
  @SerialName("tag") TAG(FilterMode.TAG),
  @SerialName("tagNamespace") TAG_NAMESPACE(FilterMode.TAG_NAMESPACE),
  @SerialName("commenter") COMMENTER(FilterMode.COMMENTER),
  @SerialName("comment") COMMENT(FilterMode.COMMENT);

  companion object {
    fun of(mode: FilterMode) = entries.first { it.mode == mode }
  }
}

/** What happened on the filter screen, or to an effect Android ran. */
@Serializable
internal enum class FilterScreenAction {
  /** A new screen; the only action without a state. */
  @SerialName("start") START,

  /** The screen's `LaunchedEffect` started. */
  @SerialName("launched") LAUNCHED,

  /** The store's filters loaded. */
  @SerialName("filtersLoaded") FILTERS_LOADED,
  @SerialName("addTapped") ADD_TAPPED,

  /** The add dialog's button was tapped. */
  @SerialName("addSubmitted") ADD_SUBMITTED,

  /** The add dialog went without being closed. */
  @SerialName("addDismissed") ADD_DISMISSED,

  /** Storing the submitted filter ended; with an id when the store added it. */
  @SerialName("filterRemembered") FILTER_REMEMBERED,

  /** A row or its checkbox was tapped. */
  @SerialName("toggleTapped") TOGGLE_TAPPED,

  /** The filter was flipped and stored. */
  @SerialName("filterTriggered") FILTER_TRIGGERED,
  @SerialName("deleteTapped") DELETE_TAPPED,
  @SerialName("deleteConfirmed") DELETE_CONFIRMED,

  /** The filter was deleted from the store. */
  @SerialName("filterForgotten") FILTER_FORGOTTEN,
}

/** A filter the store holds. */
@Serializable
internal data class StoredFilter(
  val id: Long,
  val mode: FilterScreenMode,
  val text: String,
  val enable: Boolean,
)

/**
 * V1 request. [state] is the opaque state the previous answer gave. Loaded filters carry [filters];
 * a submission [mode], [text] and [textBlank]; an action on one filter its [id], and a stored
 * switch also [enable].
 */
@Serializable
internal class FilterScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: FilterScreenAction,
  val filters: List<StoredFilter> = emptyList(),
  val mode: FilterScreenMode? = null,
  val text: String? = null,
  val textBlank: Boolean = false,
  val id: Long? = null,
  val enable: Boolean = false,
)

/** Why the add dialog refused a text. */
@Serializable
internal enum class AddFilterError {
  /** The text is blank. */
  @SerialName("empty") EMPTY,

  /** The store already holds the text for that mode. */
  @SerialName("exists") EXISTS,
}

/** A row, keyed by the store's [id]. */
@Serializable internal data class ShownFilter(val id: Long, val text: String, val enable: Boolean)

/** A mode's header and rows. */
@Serializable
internal data class FilterGroup(val mode: FilterScreenMode, val filters: List<ShownFilter>)

/**
 * What the screen renders: the list once [loaded], the modes that hold a filter in their order, the
 * tip when the list loaded empty, and the add dialog's error.
 */
@Serializable
internal data class FilterScreenView(
  val loaded: Boolean,
  val groups: List<FilterGroup> = emptyList(),
  val showTip: Boolean = false,
  val addError: AddFilterError? = null,
)

/** An effect Android runs; one on a filter acts on the filter the request named. */
@Serializable
internal enum class FilterScreenEffect {
  /** Read the store's filters. */
  @SerialName("loadFilters") LOAD_FILTERS,

  /** Show the add dialog; report its dismissal. */
  @SerialName("openAddDialog") OPEN_ADD_DIALOG,

  /** Store the submitted filter. */
  @SerialName("rememberFilter") REMEMBER_FILTER,
  @SerialName("closeAddDialog") CLOSE_ADD_DIALOG,

  /** Flip the filter and store it. */
  @SerialName("triggerFilter") TRIGGER_FILTER,

  /** Ask whether to delete the filter. */
  @SerialName("confirmDelete") CONFIRM_DELETE,

  /** Delete the filter from the store. */
  @SerialName("forgetFilter") FORGET_FILTER,
}

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class FilterScreenPlan(
  @ByteString val state: ByteArray,
  val view: FilterScreenView,
  val effects: List<FilterScreenEffect>,
)

/** The V1 native call. */
internal typealias FilterScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::filter` operation. */
internal val nativeFilterScreen: FilterScreenCall = ::nativeFilterScreenV1

/** Applies one action and validates the answer's envelope. */
internal fun planFilterScreen(
  request: FilterScreenRequest,
  nativeCall: FilterScreenCall = nativeFilterScreen,
): FilterScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<FilterScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "FilterScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "filterScreen") {
    "Unexpected filter screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  return checkNotNull(envelope.payload) { "Missing filter screen payload" }
}

/** V1 `eh_domain::screen::filter` operation. */
private external fun nativeFilterScreenV1(request: ByteBuffer, size: Int): ByteArray
