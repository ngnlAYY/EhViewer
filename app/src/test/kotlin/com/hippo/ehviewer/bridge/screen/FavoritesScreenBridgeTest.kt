package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.CLEAR_SELECTION
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.CLOSE_SHEET
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.CONFIRM_DELETE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.DOWNLOAD_SELECTION
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.DROP_REPEATED_GALLERIES
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.HIDE_FAB
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.JUMP_TO_OLDEST
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.KEEP_PLACE_ON_REFRESH
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LIST_CATEGORIES
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LIST_CLOUD
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LIST_LOCAL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LOAD_ALL_LOCAL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LOAD_CATEGORY
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.LOAD_LOCAL_MATCHES
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.NAME_CATEGORY
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.NAME_CLOUD
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.NAME_LOCAL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_DELETE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_GO_TO
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_LAST_PAGE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_MOVE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_REFRESH
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_SELECT_ALL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OFFER_SHUFFLE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.OPEN_RANDOM_LOCAL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PAGE_CLOUD
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PAGE_LOCAL
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PICK_DATE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PICK_DESTINATION
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PLAN_DELETE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.PLAN_MOVE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.REFRESH_LIST
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.REMEMBER_CATEGORIES
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.REMEMBER_CATEGORY
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.RESET_POSITION
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.RUN_BATCH
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.SEARCH_CATEGORY
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.SEARCH_LOCALLY
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.SEEK_DATE
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.SHOW_FAB
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.SHOW_SEARCH_BAR
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.TAKE_SELECTION
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.TITLE_NAME
import com.hippo.ehviewer.bridge.screen.FavoritesEffect.TITLE_NAME_KEYWORD
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class FavoritesScreenBridgeTest {
  private val wire = FavoritesScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<FavoritesRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planFavorites(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(42, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val shown = FavoritesRequest(action = FavoritesAction.QUERY_SHOWN, category = 2, keyed = true)
    assertEquals(wire.request("shownCategoryKeyword"), rustCbor.encodeToByteArray(shown).hex())
    val sheet = FavoritesRequest(action = FavoritesAction.SHEET_SHOWN, signedIn = true)
    assertEquals(wire.request("sheetSignedIn"), rustCbor.encodeToByteArray(sheet).hex())
    val planned = FavoritesRequest(action = FavoritesAction.MOVE_PLANNED, refresh = true)
    assertEquals(wire.request("movePlanned"), rustCbor.encodeToByteArray(planned).hex())
  }

  @Test
  fun theListIsNamedAfterItsCategory() {
    assertEquals(
      listOf(SHOW_SEARCH_BAR, NAME_LOCAL, TITLE_NAME, SEARCH_LOCALLY, KEEP_PLACE_ON_REFRESH),
      effects("shownLocal"),
    )
    assertEquals(
      listOf(
        SHOW_SEARCH_BAR,
        NAME_LOCAL,
        TITLE_NAME_KEYWORD,
        SEARCH_LOCALLY,
        KEEP_PLACE_ON_REFRESH,
      ),
      effects("shownLocalKeyword"),
    )
    assertEquals(listOf(NAME_CLOUD, TITLE_NAME), effects("shownCloud"))
    assertEquals(listOf(NAME_CATEGORY, TITLE_NAME), effects("shownCategory"))
    assertEquals(listOf(NAME_CATEGORY, TITLE_NAME_KEYWORD), effects("shownCategoryKeyword"))
  }

  @Test
  fun theSheetAndTheSearchLoadACategory() {
    assertEquals(listOf(LIST_LOCAL), effects("sheetSignedOut"))
    assertEquals(listOf(LIST_LOCAL, LIST_CLOUD, LIST_CATEGORIES), effects("sheetSignedIn"))
    assertEquals(
      listOf(LOAD_CATEGORY, REFRESH_LIST, REMEMBER_CATEGORY, SHOW_FAB, CLOSE_SHEET),
      effects("categoryPicked"),
    )
    assertEquals(listOf(SEARCH_CATEGORY, REFRESH_LIST), effects("searchApplied"))
    assertEquals(listOf(HIDE_FAB, CLEAR_SELECTION), effects("searchBarOpened"))
    assertEquals(listOf(SHOW_FAB), effects("searchBarClosed"))
  }

  @Test
  fun theActionButtonsMoveTheList() {
    assertEquals(
      listOf(OFFER_SHUFFLE, OFFER_GO_TO, OFFER_REFRESH, OFFER_LAST_PAGE),
      effects("fabLocal"),
    )
    assertEquals(listOf(OFFER_GO_TO, OFFER_REFRESH, OFFER_LAST_PAGE), effects("fabCloud"))
    assertEquals(listOf(OFFER_GO_TO, OFFER_REFRESH, OFFER_LAST_PAGE), effects("fabCategory"))
    assertEquals(listOf(OPEN_RANDOM_LOCAL), effects("shuffle"))
    assertEquals(listOf(PICK_DATE), effects("goTo"))
    assertEquals(listOf(SEEK_DATE, REFRESH_LIST), effects("dateChosen"))
    assertEquals(listOf(RESET_POSITION, REFRESH_LIST), effects("refresh"))
    assertEquals(listOf(RESET_POSITION, REFRESH_LIST), effects("pulled"))
    assertEquals(listOf(JUMP_TO_OLDEST, REFRESH_LIST), effects("lastPage"))
  }

  @Test
  fun theSelectionIsTakenThenDownloadedDeletedOrMoved() {
    assertEquals(
      listOf(OFFER_SELECT_ALL, OFFER_DOWNLOAD, OFFER_DELETE, OFFER_MOVE),
      effects("selectionFab"),
    )
    assertEquals(listOf(TAKE_SELECTION, DOWNLOAD_SELECTION), effects("download"))
    assertEquals(listOf(TAKE_SELECTION, CONFIRM_DELETE), effects("delete"))
    assertEquals(listOf(PLAN_DELETE), effects("deleteConfirmed"))
    assertEquals(listOf(RUN_BATCH, REFRESH_LIST), effects("deletePlanned"))
    assertEquals(listOf(RUN_BATCH), effects("deletePlannedQuiet"))
    assertEquals(listOf(LIST_LOCAL, PICK_DESTINATION), effects("moveSignedOut"))
    assertEquals(listOf(LIST_LOCAL, LIST_CATEGORIES, PICK_DESTINATION), effects("moveSignedIn"))
    assertEquals(listOf(TAKE_SELECTION, PLAN_MOVE), effects("destinationPicked"))
    assertEquals(listOf(RUN_BATCH, REFRESH_LIST), effects("movePlanned"))
    assertEquals(emptyList(), effects("moveChangesNothing"))
  }

  @Test
  fun theLocalFavoritesPageFromTheDeviceAndACategoryByItsLinks() {
    assertEquals(listOf(PAGE_LOCAL), effects("pagerLocal"))
    assertEquals(listOf(PAGE_CLOUD, DROP_REPEATED_GALLERIES), effects("pagerCloud"))
    assertEquals(listOf(PAGE_CLOUD, DROP_REPEATED_GALLERIES), effects("pagerCategory"))
    assertEquals(listOf(LOAD_ALL_LOCAL), effects("localAll"))
    assertEquals(listOf(LOAD_LOCAL_MATCHES), effects("localMatches"))
    assertEquals(listOf(REMEMBER_CATEGORIES), effects("cloudPageLoaded"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badCategory", "badFact", "badRefresh", "badPager")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = FavoritesRequest(action = FavoritesAction.REFRESH_TAPPED)
    fun answer(
      version: Int,
      module: String,
      effects: List<FavoritesEffect> = listOf(RESET_POSITION, REFRESH_LIST),
    ): FavoritesCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, FavoritesPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> { planFavorites(request, answer(1, "historyScreen")) }
    assertFailsWith<IllegalArgumentException> {
      planFavorites(request, answer(2, "favoritesScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planFavorites(request, answer(1, "favoritesScreen", listOf(REFRESH_LIST, REFRESH_LIST)))
    }
    assertEquals(
      listOf(RESET_POSITION, REFRESH_LIST),
      planFavorites(request, answer(1, "favoritesScreen")),
    )
  }
}
