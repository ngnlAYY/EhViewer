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

/** What happened in the shared gallery actions, or what an effect Android ran found. */
@Serializable
internal enum class OperationsAction {
  /** A gallery was long-pressed. */
  @SerialName("menuOpened") MENU_OPENED,

  /** Read was picked. */
  @SerialName("readPicked") READ_PICKED,

  /** Download was picked. */
  @SerialName("downloadPicked") DOWNLOAD_PICKED,

  /** Delete the download was picked. */
  @SerialName("deletePicked") DELETE_PICKED,

  /** Add to the favourites was picked. */
  @SerialName("favouritePicked") FAVOURITE_PICKED,

  /** Remove from the favourites was picked. */
  @SerialName("unfavouritePicked") UNFAVOURITE_PICKED,

  /** Move was picked. */
  @SerialName("movePicked") MOVE_PICKED,

  /** A favourite change from the menu ran. */
  @SerialName("favouriteChanged") FAVOURITE_CHANGED,

  /** Galleries are to be downloaded. */
  @SerialName("downloadRequested") DOWNLOAD_REQUESTED,

  /** The galleries were sorted into listed and new ones. */
  @SerialName("entriesSorted") ENTRIES_SORTED,

  /** The default label was checked. */
  @SerialName("labelChecked") LABEL_CHECKED,

  /** A label was picked for the new galleries. */
  @SerialName("labelPicked") LABEL_PICKED,

  /** A favourite change was asked for. */
  @SerialName("favouriteRequested") FAVOURITE_REQUESTED,

  /** A removal was asked for. */
  @SerialName("removeRequested") REMOVE_REQUESTED,

  /** The removal was confirmed. */
  @SerialName("removalConfirmed") REMOVAL_CONFIRMED,

  /** A move was asked for. */
  @SerialName("moveRequested") MOVE_REQUESTED,

  /** A label was chosen for the move. */
  @SerialName("labelChosen") LABEL_CHOSEN,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class OperationsRequest(
  @EncodeDefault val version: Int = 1,
  val action: OperationsAction,
  val downloaded: Boolean = false,
  val favorited: Boolean = false,
  val adding: Boolean = false,
  val failed: Boolean = false,
  val notifications: Boolean = false,
  val existing: Boolean = false,
  val added: Boolean = false,
  val direct: Boolean = false,
  val useDefault: Boolean = false,
  val remember: Boolean = false,
  val chooser: Boolean = false,
  val fetchNote: Boolean = false,
  val range: Boolean = false,
  val removeFiles: Boolean = false,
  val found: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class OperationsEffect {
  /** Offer to read the gallery. */
  @SerialName("offerRead") OFFER_READ,

  /** Offer to download it. */
  @SerialName("offerDownload") OFFER_DOWNLOAD,

  /** Offer to delete its download. */
  @SerialName("offerDelete") OFFER_DELETE,

  /** Offer to add it to the favourites. */
  @SerialName("offerFavourite") OFFER_FAVOURITE,

  /** Offer to remove it from the favourites. */
  @SerialName("offerUnfavourite") OFFER_UNFAVOURITE,

  /** Offer to move its download to another label. */
  @SerialName("offerMove") OFFER_MOVE,

  /** Show the actions offered; report the one picked. */
  @SerialName("pickAction") PICK_ACTION,

  /** Record the visit in the history. */
  @SerialName("recordVisit") RECORD_VISIT,

  /** Open the reader. */
  @SerialName("openReader") OPEN_READER,

  /** Download the gallery; report [OperationsAction.DOWNLOAD_REQUESTED]. */
  @SerialName("startDownload") START_DOWNLOAD,

  /** Remove its download; report [OperationsAction.REMOVE_REQUESTED]. */
  @SerialName("removeDownload") REMOVE_DOWNLOAD,

  /**
   * Change its favourite; report [OperationsAction.FAVOURITE_REQUESTED], then
   * [OperationsAction.FAVOURITE_CHANGED].
   */
  @SerialName("addFavourite") ADD_FAVOURITE,

  /** Remove it from the favourites; report [OperationsAction.FAVOURITE_CHANGED]. */
  @SerialName("removeFavourite") REMOVE_FAVOURITE,

  /** Move its download; report [OperationsAction.MOVE_REQUESTED]. */
  @SerialName("moveDownload") MOVE_DOWNLOAD,

  /** Say the gallery was added to the favourites. */
  @SerialName("sayFavourited") SAY_FAVOURITED,

  /** Say it could not be added. */
  @SerialName("sayFavouriteFailed") SAY_FAVOURITE_FAILED,

  /** Say it was removed from the favourites. */
  @SerialName("sayUnfavourited") SAY_UNFAVOURITED,

  /** Say it could not be removed. */
  @SerialName("sayUnfavouriteFailed") SAY_UNFAVOURITE_FAILED,

  /** Ask for the notification permission; go on whatever the answer. */
  @SerialName("askNotifications") ASK_NOTIFICATIONS,

  /** Sort the galleries; report [OperationsAction.ENTRIES_SORTED]. */
  @SerialName("sortEntries") SORT_ENTRIES,

  /** Resume the galleries already listed. */
  @SerialName("resumeExisting") RESUME_EXISTING,

  /** Check the default label; report [OperationsAction.LABEL_CHECKED]. */
  @SerialName("checkLabel") CHECK_LABEL,

  /** Say the galleries were added to the download list. */
  @SerialName("sayAdded") SAY_ADDED,

  /** Start the new galleries in the default label. */
  @SerialName("startWithDefault") START_WITH_DEFAULT,

  /** Start the new galleries without a label. */
  @SerialName("startUnlabelled") START_UNLABELLED,

  /** Ask for a label; report [OperationsAction.LABEL_PICKED]. */
  @SerialName("askLabel") ASK_LABEL,

  /** Start the new galleries in the label picked. */
  @SerialName("startWithPicked") START_WITH_PICKED,

  /** Make the label picked the default. */
  @SerialName("rememberLabel") REMEMBER_LABEL,

  /** Forget the default label. */
  @SerialName("forgetLabel") FORGET_LABEL,

  /** Load the gallery's note. */
  @SerialName("fetchNote") FETCH_NOTE,

  /** Ask where to put the gallery, with its note. */
  @SerialName("askSlot") ASK_SLOT,

  /** Apply the slot and note picked. */
  @SerialName("applyPicked") APPLY_PICKED,

  /** Apply the slot that decided, without a note. */
  @SerialName("applyChosen") APPLY_CHOSEN,

  /** Ask to confirm the removal; report [OperationsAction.REMOVAL_CONFIRMED]. */
  @SerialName("confirmRemove") CONFIRM_REMOVE,

  /** Remember whether the box to delete the files was checked. */
  @SerialName("rememberRemoveFiles") REMEMBER_REMOVE_FILES,

  /** Remove the download, with its files when the box was checked. */
  @SerialName("deleteDownload") DELETE_DOWNLOAD,

  /** Remove the downloads. */
  @SerialName("deleteRange") DELETE_RANGE,

  /** Delete the downloads' files. */
  @SerialName("deleteFiles") DELETE_FILES,

  /** Ask for a label; report [OperationsAction.LABEL_CHOSEN]. */
  @SerialName("pickLabel") PICK_LABEL,

  /** Move the downloads to the label chosen. */
  @SerialName("changeLabel") CHANGE_LABEL,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class OperationsPlan(val effects: List<OperationsEffect>)

/** The V1 native call. */
internal typealias CommonOperationsCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::common_operations` operation. */
internal val nativeCommonOperations: CommonOperationsCall = ::nativeCommonOperationsScreenV1

/** Plans one step and validates the answer's envelope and effects. */
internal fun planCommonOperations(
  request: OperationsRequest,
  nativeCall: CommonOperationsCall = nativeCommonOperations,
): List<OperationsEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<OperationsPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "CommonOperationsScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "commonOperations") {
    "Unexpected common operations contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing common operations payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated common operations effect" }
  return effects
}

/** V1 `eh_domain::screen::common_operations` operation. */
private external fun nativeCommonOperationsScreenV1(request: ByteBuffer, size: Int): ByteArray
