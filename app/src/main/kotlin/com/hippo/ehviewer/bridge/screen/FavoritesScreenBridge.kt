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

/** What happened on the favourites, or to an effect Android ran. */
@Serializable
internal enum class FavoritesAction {
  /** The list shows a query. */
  @SerialName("queryShown") QUERY_SHOWN,

  /** The category sheet is built. */
  @SerialName("sheetShown") SHEET_SHOWN,

  /** A category was picked in the sheet. */
  @SerialName("categoryPicked") CATEGORY_PICKED,

  /** A search was applied. */
  @SerialName("searchApplied") SEARCH_APPLIED,

  /** The search bar opened or closed. */
  @SerialName("searchBarToggled") SEARCH_BAR_TOGGLED,

  /** The action buttons are built. */
  @SerialName("fabShown") FAB_SHOWN,

  /** The shuffle button. */
  @SerialName("shuffleTapped") SHUFFLE_TAPPED,

  /** The go-to button. */
  @SerialName("goToTapped") GO_TO_TAPPED,

  /** A date was picked. */
  @SerialName("dateChosen") DATE_CHOSEN,

  /** The refresh button. */
  @SerialName("refreshTapped") REFRESH_TAPPED,

  /** The list was pulled down at its start. */
  @SerialName("listPulled") LIST_PULLED,

  /** The last-page button. */
  @SerialName("lastPageTapped") LAST_PAGE_TAPPED,

  /** The action buttons are built while galleries are selected. */
  @SerialName("selectionFabShown") SELECTION_FAB_SHOWN,

  /** The download button. */
  @SerialName("downloadTapped") DOWNLOAD_TAPPED,

  /** The delete button. */
  @SerialName("deleteTapped") DELETE_TAPPED,

  /** The delete was confirmed. */
  @SerialName("deleteConfirmed") DELETE_CONFIRMED,

  /** The delete's batch was planned. */
  @SerialName("deletePlanned") DELETE_PLANNED,

  /** The move button. */
  @SerialName("moveTapped") MOVE_TAPPED,

  /** A destination was picked. */
  @SerialName("destinationPicked") DESTINATION_PICKED,

  /** The move's batch was planned. */
  @SerialName("movePlanned") MOVE_PLANNED,

  /** The list's pages are set up for a category. */
  @SerialName("pagerShown") PAGER_SHOWN,

  /** The local favourites' pages load again. */
  @SerialName("localSourceCreated") LOCAL_SOURCE_CREATED,

  /** A cloud page loaded. */
  @SerialName("cloudPageLoaded") CLOUD_PAGE_LOADED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class FavoritesRequest(
  @EncodeDefault val version: Int = 1,
  val action: FavoritesAction,
  val category: Int? = null,
  val keyed: Boolean = false,
  val signedIn: Boolean = false,
  val expanded: Boolean = false,
  val refresh: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class FavoritesEffect {
  /** Bring the search bar back into view. */
  @SerialName("showSearchBar") SHOW_SEARCH_BAR,

  /** Name the list "Local favorites". */
  @SerialName("nameLocal") NAME_LOCAL,

  /** Name the list "Cloud favorites". */
  @SerialName("nameCloud") NAME_CLOUD,

  /** Name the list after its cloud category. */
  @SerialName("nameCategory") NAME_CATEGORY,

  /** Title: the name. */
  @SerialName("titleName") TITLE_NAME,

  /** Title: the name and the keyword. */
  @SerialName("titleNameKeyword") TITLE_NAME_KEYWORD,

  /** Search the favourites on the device. */
  @SerialName("searchLocally") SEARCH_LOCALLY,

  /** Keep the list's place when it reloads. */
  @SerialName("keepPlaceOnRefresh") KEEP_PLACE_ON_REFRESH,

  /** Sheet or move row: the local favourites. */
  @SerialName("listLocal") LIST_LOCAL,

  /** Sheet row: every cloud favourite. */
  @SerialName("listCloud") LIST_CLOUD,

  /** Sheet or move rows: the ten cloud categories. */
  @SerialName("listCategories") LIST_CATEGORIES,

  /** Load the picked category in place of the list's query. */
  @SerialName("loadCategory") LOAD_CATEGORY,

  /** Reload the list. */
  @SerialName("refreshList") REFRESH_LIST,

  /** Remember the picked category. */
  @SerialName("rememberCategory") REMEMBER_CATEGORY,

  /** Show the action button again. */
  @SerialName("showFab") SHOW_FAB,

  /** Hide the action button. */
  @SerialName("hideFab") HIDE_FAB,

  /** Close the side sheet. */
  @SerialName("closeSheet") CLOSE_SHEET,

  /** Load the list's category with the search's keyword. */
  @SerialName("searchCategory") SEARCH_CATEGORY,

  /** Clear the selection. */
  @SerialName("clearSelection") CLEAR_SELECTION,

  /** Offer the shuffle button. */
  @SerialName("offerShuffle") OFFER_SHUFFLE,

  /** Offer the go-to button. */
  @SerialName("offerGoTo") OFFER_GO_TO,

  /** Offer the refresh button. */
  @SerialName("offerRefresh") OFFER_REFRESH,

  /** Offer the last-page button. */
  @SerialName("offerLastPage") OFFER_LAST_PAGE,

  /** Open a random local favourite, when there is one. */
  @SerialName("openRandomLocal") OPEN_RANDOM_LOCAL,

  /** Ask for a date; report dateChosen once one is picked. */
  @SerialName("pickDate") PICK_DATE,

  /** Load the list from the picked date. */
  @SerialName("seekDate") SEEK_DATE,

  /** Load the list from the start. */
  @SerialName("resetPosition") RESET_POSITION,

  /** Load the list's oldest favourites. */
  @SerialName("jumpToOldest") JUMP_TO_OLDEST,

  /** Offer the select-all button. */
  @SerialName("offerSelectAll") OFFER_SELECT_ALL,

  /** Offer the download button. */
  @SerialName("offerDownload") OFFER_DOWNLOAD,

  /** Offer the delete button. */
  @SerialName("offerDelete") OFFER_DELETE,

  /** Offer the move button. */
  @SerialName("offerMove") OFFER_MOVE,

  /** Take the selected galleries, leaving none selected. */
  @SerialName("takeSelection") TAKE_SELECTION,

  /** Download the taken galleries. */
  @SerialName("downloadSelection") DOWNLOAD_SELECTION,

  /** Ask to delete the taken galleries; report deleteConfirmed once confirmed. */
  @SerialName("confirmDelete") CONFIRM_DELETE,

  /** Plan the delete's batch for the list's category; report deletePlanned. */
  @SerialName("planDelete") PLAN_DELETE,

  /** Ask which of the listed rows to move to; report destinationPicked. */
  @SerialName("pickDestination") PICK_DESTINATION,

  /** Plan the move's batch from the list's category to the picked one; report movePlanned. */
  @SerialName("planMove") PLAN_MOVE,

  /** Run the planned batch on the taken galleries; a failure shows and the steps go on. */
  @SerialName("runBatch") RUN_BATCH,

  /** Page the local favourites from the device, twenty at a time. */
  @SerialName("pageLocal") PAGE_LOCAL,

  /** Page the cloud favourites by the site's links. */
  @SerialName("pageCloud") PAGE_CLOUD,

  /** Drop a gallery an earlier page of the same load listed. */
  @SerialName("dropRepeatedGalleries") DROP_REPEATED_GALLERIES,

  /** Load every local favourite. */
  @SerialName("loadAllLocal") LOAD_ALL_LOCAL,

  /** Load the local favourites that match the keyword. */
  @SerialName("loadLocalMatches") LOAD_LOCAL_MATCHES,

  /** Remember the loaded categories' names and counts, and their total as the cloud's count. */
  @SerialName("rememberCategories") REMEMBER_CATEGORIES,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class FavoritesPlan(val effects: List<FavoritesEffect>)

/** The V1 native call. */
internal typealias FavoritesCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::favorites` operation. */
internal val nativeFavorites: FavoritesCall = ::nativeFavoritesScreenV1

/** Applies one step and validates the answer's envelope and effects. */
internal fun planFavorites(
  request: FavoritesRequest,
  nativeCall: FavoritesCall = nativeFavorites,
): List<FavoritesEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<FavoritesPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "FavoritesScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "favoritesScreen") {
    "Unexpected favourites contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing favourites payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated favourites effect" }
  return effects
}

/** V1 `eh_domain::screen::favorites` operation. */
private external fun nativeFavoritesScreenV1(request: ByteBuffer, size: Int): ByteArray
