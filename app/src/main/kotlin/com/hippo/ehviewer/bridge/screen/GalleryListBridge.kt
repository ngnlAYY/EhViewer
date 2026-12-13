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

/** What happened on the gallery list, or to an effect Android ran. */
@Serializable
internal enum class GalleryListAction {
  /** The list shows a query. */
  @SerialName("queryShown") QUERY_SHOWN,

  /** The list needs its title. */
  @SerialName("titleShown") TITLE_SHOWN,

  /** A toplist was picked in the side sheet. */
  @SerialName("toplistPicked") TOPLIST_PICKED,

  /** A search was applied. */
  @SerialName("searchApplied") SEARCH_APPLIED,

  /** The action buttons are built. */
  @SerialName("fabShown") FAB_SHOWN,

  /** The shuffle button. */
  @SerialName("shuffleTapped") SHUFFLE_TAPPED,

  /** The refresh button. */
  @SerialName("refreshTapped") REFRESH_TAPPED,

  /** The list was pulled down at its start. */
  @SerialName("listPulled") LIST_PULLED,

  /** The go-to button. */
  @SerialName("goToTapped") GO_TO_TAPPED,

  /** The page dialog's input was confirmed. */
  @SerialName("pageEntered") PAGE_ENTERED,

  /** The page dialog closed on a page. */
  @SerialName("pageChosen") PAGE_CHOSEN,

  /** A date was picked. */
  @SerialName("dateChosen") DATE_CHOSEN,

  /** The last-page button. */
  @SerialName("lastPageTapped") LAST_PAGE_TAPPED,
}

/** Whether a query's keyword is empty or has text; a missing one is null. */
@Serializable
internal enum class ListKeyword {
  @SerialName("empty") EMPTY,
  @SerialName("text") TEXT,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class GalleryListRequest(
  @EncodeDefault val version: Int = 1,
  val action: GalleryListAction,
  val mode: Int? = null,
  val keyword: ListKeyword? = null,
  val toplist: String? = null,
  val category: Int? = null,
  val advancedSearch: Int? = null,
  val appName: Boolean = false,
  val page: Int? = null,
)

/** What Android runs, in order. */
@Serializable
internal enum class GalleryListEffect {
  /** Make the query's category the search's. */
  @SerialName("rememberCategory") REMEMBER_CATEGORY,

  /** Show the keyword in the search field. */
  @SerialName("showKeyword") SHOW_KEYWORD,

  /** Show the keyword quoted after `uploader:`. */
  @SerialName("showUploaderKeyword") SHOW_UPLOADER_KEYWORD,

  /** Show the keyword wrapped as a tag. */
  @SerialName("showTagKeyword") SHOW_TAG_KEYWORD,

  /** Empty the search field. */
  @SerialName("clearSearchField") CLEAR_SEARCH_FIELD,

  /** Title: What's hot. */
  @SerialName("titleWhatsHot") TITLE_WHATS_HOT,

  /** Title: the all-time toplist. */
  @SerialName("titleAllTime") TITLE_ALL_TIME,

  /** Title: the past year's toplist. */
  @SerialName("titlePastYear") TITLE_PAST_YEAR,

  /** Title: the past month's toplist. */
  @SerialName("titlePastMonth") TITLE_PAST_MONTH,

  /** Title: yesterday's toplist. */
  @SerialName("titleYesterday") TITLE_YESTERDAY,

  /** Title: the keyword wrapped as a tag. */
  @SerialName("titleTag") TITLE_TAG,

  /** Title: the keyword quoted after `uploader:`. */
  @SerialName("titleUploader") TITLE_UPLOADER,

  /** Title: the keyword. */
  @SerialName("titleKeyword") TITLE_KEYWORD,

  /** Title: the app's name. */
  @SerialName("titleAppName") TITLE_APP_NAME,

  /** Title: "Homepage". */
  @SerialName("titleHomepage") TITLE_HOMEPAGE,

  /** Title: the subscriptions. */
  @SerialName("titleSubscription") TITLE_SUBSCRIPTION,

  /** Title: the query's one category. */
  @SerialName("titleCategory") TITLE_CATEGORY,

  /** No title: the search field's hint shows. */
  @SerialName("noTitle") NO_TITLE,

  /** Remember the picked toplist. */
  @SerialName("rememberToplist") REMEMBER_TOPLIST,

  /** Load the picked toplist in place of the list's query. */
  @SerialName("loadToplist") LOAD_TOPLIST,

  /** Reload the list. */
  @SerialName("refreshList") REFRESH_LIST,

  /** Show the action button again. */
  @SerialName("showFab") SHOW_FAB,

  /** Close the side sheet. */
  @SerialName("closeSheet") CLOSE_SHEET,

  /** Start a home list query with the search's text and filters. */
  @SerialName("newQuery") NEW_QUERY,

  /** Start a subscriptions query with them. */
  @SerialName("newSubscriptionQuery") NEW_SUBSCRIPTION_QUERY,

  /** Load the new query in place of the list's. */
  @SerialName("replaceQuery") REPLACE_QUERY,

  /** Wait for the search bar to close. */
  @SerialName("awaitSearchBarClosed") AWAIT_SEARCH_BAR_CLOSED,

  /** Open the new query as another list. */
  @SerialName("openList") OPEN_LIST,

  /** Offer the shuffle button. */
  @SerialName("offerShuffle") OFFER_SHUFFLE,

  /** Offer the refresh button. */
  @SerialName("offerRefresh") OFFER_REFRESH,

  /** Offer the go-to button. */
  @SerialName("offerGoTo") OFFER_GO_TO,

  /** Offer the last-page button. */
  @SerialName("offerLastPage") OFFER_LAST_PAGE,

  /** Load from a random place. */
  @SerialName("shuffleRange") SHUFFLE_RANGE,

  /** Load from the start. */
  @SerialName("resetRange") RESET_RANGE,

  /**
   * Ask for a toplist page; report pageEntered for each input confirmed and pageChosen once the
   * dialog closes.
   */
  @SerialName("askToplistPage") ASK_TOPLIST_PAGE,

  /** Ask for a date; report dateChosen once one is picked. */
  @SerialName("pickDate") PICK_DATE,

  /** Keep the dialog open and say the input is not a number. */
  @SerialName("rejectInvalidNumber") REJECT_INVALID_NUMBER,

  /** Keep the dialog open and say the page is out of range. */
  @SerialName("rejectOutOfRange") REJECT_OUT_OF_RANGE,

  /** Close the dialog on the page. */
  @SerialName("acceptPage") ACCEPT_PAGE,

  /** Load the chosen toplist page. */
  @SerialName("goToToplistPage") GO_TO_TOPLIST_PAGE,

  /** Load the list from the picked date. */
  @SerialName("seekDate") SEEK_DATE,

  /** Load the toplist's last page. */
  @SerialName("jumpToLastToplistPage") JUMP_TO_LAST_TOPLIST_PAGE,

  /** Load the list's oldest galleries. */
  @SerialName("jumpToOldest") JUMP_TO_OLDEST,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class GalleryListPlan(val effects: List<GalleryListEffect>)

/** The V1 native call. */
internal typealias GalleryListCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::gallery_list` operation. */
internal val nativeGalleryList: GalleryListCall = ::nativeGalleryListV1

/** Applies one step and validates the answer's envelope and effects. */
internal fun planGalleryList(
  request: GalleryListRequest,
  nativeCall: GalleryListCall = nativeGalleryList,
): List<GalleryListEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<GalleryListPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "GalleryList",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "galleryList") {
    "Unexpected gallery list contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing gallery list payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated gallery list effect" }
  return effects
}

/** V1 `eh_domain::screen::gallery_list` operation. */
private external fun nativeGalleryListV1(request: ByteBuffer, size: Int): ByteArray
