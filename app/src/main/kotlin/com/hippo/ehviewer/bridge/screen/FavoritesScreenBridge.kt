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

  /** Sheet row: the local favourites. */
  @SerialName("listLocal") LIST_LOCAL,

  /** Sheet row: every cloud favourite. */
  @SerialName("listCloud") LIST_CLOUD,

  /** Sheet rows: the ten cloud categories. */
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
