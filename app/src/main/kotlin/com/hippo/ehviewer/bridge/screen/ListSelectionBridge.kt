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

/** What happened on a list whose items can be selected. */
@Serializable
internal enum class SelectionAction {
  /** An item was tapped. */
  @SerialName("itemTapped") ITEM_TAPPED,

  /** An item was long-pressed. */
  @SerialName("itemLongPressed") ITEM_LONG_PRESSED,

  /** The select-all button. */
  @SerialName("selectAllTapped") SELECT_ALL_TAPPED,

  /** The main action button opened or closed its menu. */
  @SerialName("menuToggled") MENU_TOGGLED,

  /** The list shows, with items selected or not. */
  @SerialName("selectionShown") SELECTION_SHOWN,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class SelectionRequest(
  @EncodeDefault val version: Int = 1,
  val action: SelectionAction,
  val selecting: Boolean = false,
  val checked: Boolean = false,
  val expanded: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class SelectionEffect {
  /** Select the item. */
  @SerialName("checkItem") CHECK_ITEM,

  /** Deselect the item. */
  @SerialName("uncheckItem") UNCHECK_ITEM,

  /** Open the item. */
  @SerialName("openItem") OPEN_ITEM,

  /** Select every item the list has loaded. */
  @SerialName("checkLoaded") CHECK_LOADED,

  /** Keep the menu open. */
  @SerialName("openMenu") OPEN_MENU,

  /** Keep the menu closed. */
  @SerialName("closeMenu") CLOSE_MENU,

  /** Clear the selection. */
  @SerialName("clearSelection") CLEAR_SELECTION,

  /** Show the action button with its menu open, and keep it open on a tap elsewhere. */
  @SerialName("pinMenu") PIN_MENU,

  /** The menu offers what acts on the selection. */
  @SerialName("offerSelectionActions") OFFER_SELECTION_ACTIONS,

  /** The menu offers the list's own actions. */
  @SerialName("offerListActions") OFFER_LIST_ACTIONS,

  /** The drawer cannot be swiped open. */
  @SerialName("lockDrawer") LOCK_DRAWER,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class SelectionPlan(val effects: List<SelectionEffect>)

/** The V1 native call. */
internal typealias ListSelectionCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::list_selection` operation. */
internal val nativeListSelection: ListSelectionCall = ::nativeListSelectionV1

/** Plans one step and validates the answer's envelope and effects. */
internal fun planListSelection(
  request: SelectionRequest,
  nativeCall: ListSelectionCall = nativeListSelection,
): List<SelectionEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<SelectionPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ListSelection",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "listSelection") {
    "Unexpected list selection contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing list selection payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated list selection effect" }
  return effects
}

/** V1 `eh_domain::screen::list_selection` operation. */
private external fun nativeListSelectionV1(request: ByteBuffer, size: Int): ByteArray
