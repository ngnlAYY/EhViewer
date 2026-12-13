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

/** What happened on the quick search sheet, or to an effect Android ran. */
@Serializable
internal enum class QuickSearchesAction {
  /** The sheet was shown. */
  @SerialName("sheetShown") SHEET_SHOWN,

  /** The sheet's help button. */
  @SerialName("readmeTapped") README_TAPPED,

  /** The sheet's add button, with the list's mode. */
  @SerialName("addTapped") ADD_TAPPED,

  /** The list's query was checked against the saved ones. */
  @SerialName("duplicateChecked") DUPLICATE_CHECKED,

  /** The name dialog's input was checked. */
  @SerialName("nameChecked") NAME_CHECKED,

  /** A quick search was swiped away. */
  @SerialName("deleteSwiped") DELETE_SWIPED,

  /** The delete confirmation closed. */
  @SerialName("deleteAnswered") DELETE_ANSWERED,

  /** A quick search was tapped, with the list's mode. */
  @SerialName("quickSearchTapped") QUICK_SEARCH_TAPPED,

  /** A drag ended. */
  @SerialName("dragStopped") DRAG_STOPPED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class QuickSearchesRequest(
  @EncodeDefault val version: Int = 1,
  val action: QuickSearchesAction,
  val mode: Int? = null,
  val duplicate: Boolean = false,
  val empty: Boolean = false,
  val taken: Boolean = false,
  val confirmed: Boolean = false,
  val changed: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class QuickSearchesEffect {
  /** Load the saved quick searches into the sheet. */
  @SerialName("loadQuickSearches") LOAD_QUICK_SEARCHES,

  /** Say what a quick search keeps. */
  @SerialName("showReadme") SHOW_README,

  /** Say an image search cannot be a quick search. */
  @SerialName("showImageSearchRefused") SHOW_IMAGE_SEARCH_REFUSED,

  /** Check the list's query and progress against the saved quick searches. */
  @SerialName("checkDuplicate") CHECK_DUPLICATE,

  /** Name the duplicate. */
  @SerialName("showDuplicate") SHOW_DUPLICATE,

  /** Ask for a name. */
  @SerialName("askName") ASK_NAME,

  /** Keep the dialog open and say the name is empty. */
  @SerialName("rejectEmptyName") REJECT_EMPTY_NAME,

  /** Keep the dialog open and say the name is in use. */
  @SerialName("rejectTakenName") REJECT_TAKEN_NAME,

  /** Add the named quick search to the database. */
  @SerialName("insertQuickSearch") INSERT_QUICK_SEARCH,

  /** Add it to the sheet. */
  @SerialName("appendQuickSearch") APPEND_QUICK_SEARCH,

  /** Remember the dialog's save-progress choice. */
  @SerialName("rememberSaveProgress") REMEMBER_SAVE_PROGRESS,

  /** Ask whether to delete the swiped quick search. */
  @SerialName("confirmDelete") CONFIRM_DELETE,

  /** Delete it from the database. */
  @SerialName("deleteQuickSearch") DELETE_QUICK_SEARCH,

  /** Renumber the quick searches after it. */
  @SerialName("renumberQuickSearches") RENUMBER_QUICK_SEARCHES,

  /** Remove it from the sheet. */
  @SerialName("removeQuickSearch") REMOVE_QUICK_SEARCH,

  /** Put the swiped row back. */
  @SerialName("resetSwipe") RESET_SWIPE,

  /** Open the tapped quick search as another list. */
  @SerialName("openList") OPEN_LIST,

  /** Load the tapped quick search in place of the list's query. */
  @SerialName("replaceList") REPLACE_LIST,

  /** Reload the list. */
  @SerialName("refreshList") REFRESH_LIST,

  /** Show the floating button again. */
  @SerialName("showFab") SHOW_FAB,

  /** Close the sheet. */
  @SerialName("closeSheet") CLOSE_SHEET,

  /** Save the rows the drag moved. */
  @SerialName("saveOrder") SAVE_ORDER,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class QuickSearchesPlan(val effects: List<QuickSearchesEffect>)

/** The V1 native call. */
internal typealias QuickSearchesCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::quick_searches` operation. */
internal val nativeQuickSearches: QuickSearchesCall = ::nativeQuickSearchesV1

/** Applies one step and validates the answer's envelope and effects. */
internal fun planQuickSearches(
  request: QuickSearchesRequest,
  nativeCall: QuickSearchesCall = nativeQuickSearches,
): List<QuickSearchesEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<QuickSearchesPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "QuickSearches",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "quickSearches") {
    "Unexpected quick searches contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing quick searches payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated quick searches effect" }
  return effects
}

/** V1 `eh_domain::screen::quick_searches` operation. */
private external fun nativeQuickSearchesV1(request: ByteBuffer, size: Int): ByteArray
