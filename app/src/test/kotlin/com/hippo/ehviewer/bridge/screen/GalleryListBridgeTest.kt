package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.ACCEPT_PAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.ASK_TOPLIST_PAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.AWAIT_SEARCH_BAR_CLOSED
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.CLEAR_SEARCH_FIELD
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.CLOSE_SHEET
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.GO_TO_TOPLIST_PAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.JUMP_TO_LAST_TOPLIST_PAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.JUMP_TO_OLDEST
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.LOAD_TOPLIST
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.NEW_QUERY
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.NEW_SUBSCRIPTION_QUERY
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.NO_TITLE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.OFFER_GO_TO
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.OFFER_LAST_PAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.OFFER_REFRESH
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.OFFER_SHUFFLE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.OPEN_LIST
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.PICK_DATE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REFRESH_LIST
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REJECT_INVALID_NUMBER
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REJECT_OUT_OF_RANGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REMEMBER_CATEGORY
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REMEMBER_TOPLIST
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.REPLACE_QUERY
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.RESET_RANGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SEEK_DATE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SHOW_FAB
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SHOW_KEYWORD
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SHOW_TAG_KEYWORD
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SHOW_UPLOADER_KEYWORD
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.SHUFFLE_RANGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_ALL_TIME
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_APP_NAME
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_CATEGORY
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_HOMEPAGE
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_KEYWORD
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_PAST_MONTH
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_PAST_YEAR
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_SUBSCRIPTION
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_TAG
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_UPLOADER
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_WHATS_HOT
import com.hippo.ehviewer.bridge.screen.GalleryListEffect.TITLE_YESTERDAY
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class GalleryListBridgeTest {
  private val wire = GalleryListWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<GalleryListRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planGalleryList(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(42, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val allTime =
      GalleryListRequest(
        action = GalleryListAction.TITLE_SHOWN,
        mode = 6,
        keyword = ListKeyword.TEXT,
        toplist = "11",
        category = -1,
        advancedSearch = -1,
      )
    assertEquals(wire.request("titleAllTime"), rustCbor.encodeToByteArray(allTime).hex())
  }

  @Test
  fun theSearchFieldShowsTheQuery() {
    assertEquals(listOf(CLEAR_SEARCH_FIELD), effects("shownHome"))
    assertEquals(listOf(SHOW_KEYWORD), effects("shownKeyword"))
    assertEquals(listOf(SHOW_UPLOADER_KEYWORD), effects("shownUploader"))
    assertEquals(listOf(SHOW_TAG_KEYWORD), effects("shownTag"))
    assertEquals(listOf(CLEAR_SEARCH_FIELD), effects("shownToplist"))
    assertEquals(listOf(REMEMBER_CATEGORY, CLEAR_SEARCH_FIELD), effects("shownCategory"))
  }

  @Test
  fun eachListHasItsTitle() {
    for ((name, title) in
      listOf(
        "titleHomepage" to TITLE_HOMEPAGE,
        "titleAppName" to TITLE_APP_NAME,
        "titleWhatsHot" to TITLE_WHATS_HOT,
        "titleSubscription" to TITLE_SUBSCRIPTION,
        "titleAllTime" to TITLE_ALL_TIME,
        "titlePastYear" to TITLE_PAST_YEAR,
        "titlePastMonth" to TITLE_PAST_MONTH,
        "titleYesterday" to TITLE_YESTERDAY,
        "titleTag" to TITLE_TAG,
        "titleUploader" to TITLE_UPLOADER,
        "titleKeyword" to TITLE_KEYWORD,
        "titleCategory" to TITLE_CATEGORY,
        "noTitle" to NO_TITLE,
      )) {
      assertEquals(listOf(title), effects(name), name)
    }
  }

  @Test
  fun aSearchOrAToplistLoadsTheList() {
    assertEquals(
      listOf(REMEMBER_TOPLIST, LOAD_TOPLIST, REFRESH_LIST, SHOW_FAB, CLOSE_SHEET),
      effects("toplistPicked"),
    )
    assertEquals(listOf(NEW_QUERY, REPLACE_QUERY, REFRESH_LIST), effects("searchHome"))
    assertEquals(
      listOf(NEW_SUBSCRIPTION_QUERY, REPLACE_QUERY, REFRESH_LIST),
      effects("searchSubscription"),
    )
    assertEquals(listOf(NEW_QUERY, AWAIT_SEARCH_BAR_CLOSED, OPEN_LIST), effects("searchToplist"))
  }

  @Test
  fun theActionButtonsMoveTheList() {
    assertEquals(
      listOf(OFFER_SHUFFLE, OFFER_REFRESH, OFFER_GO_TO, OFFER_LAST_PAGE),
      effects("fabHome"),
    )
    assertEquals(listOf(OFFER_REFRESH, OFFER_GO_TO, OFFER_LAST_PAGE), effects("fabToplist"))
    assertEquals(listOf(OFFER_REFRESH), effects("fabWhatsHot"))
    assertEquals(listOf(SHUFFLE_RANGE, REFRESH_LIST), effects("shuffle"))
    assertEquals(listOf(RESET_RANGE, REFRESH_LIST), effects("refresh"))
    assertEquals(listOf(RESET_RANGE, REFRESH_LIST), effects("pulled"))
    assertEquals(listOf(ASK_TOPLIST_PAGE), effects("goToToplist"))
    assertEquals(listOf(PICK_DATE), effects("goToDate"))
    assertEquals(listOf(REJECT_INVALID_NUMBER), effects("pageNotANumber"))
    assertEquals(listOf(REJECT_OUT_OF_RANGE), effects("pageOutOfRange"))
    assertEquals(listOf(ACCEPT_PAGE), effects("pageAccepted"))
    assertEquals(listOf(GO_TO_TOPLIST_PAGE, REFRESH_LIST), effects("pageChosen"))
    assertEquals(listOf(SEEK_DATE, REFRESH_LIST), effects("dateChosen"))
    assertEquals(listOf(JUMP_TO_LAST_TOPLIST_PAGE, REFRESH_LIST), effects("lastPageToplist"))
    assertEquals(listOf(JUMP_TO_OLDEST, REFRESH_LIST), effects("lastPage"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badMode", "badFact", "badPage")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = GalleryListRequest(action = GalleryListAction.SHUFFLE_TAPPED)
    fun answer(
      version: Int,
      module: String,
      effects: List<GalleryListEffect> = listOf(SHUFFLE_RANGE, REFRESH_LIST),
    ): GalleryListCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, GalleryListPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryList(request, answer(1, "quickSearches"))
    }
    assertFailsWith<IllegalArgumentException> { planGalleryList(request, answer(2, "galleryList")) }
    assertFailsWith<IllegalArgumentException> {
      planGalleryList(request, answer(1, "galleryList", listOf(REFRESH_LIST, REFRESH_LIST)))
    }
    assertEquals(
      listOf(SHUFFLE_RANGE, REFRESH_LIST),
      planGalleryList(request, answer(1, "galleryList")),
    )
  }
}
