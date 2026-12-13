package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.APPEND_QUICK_SEARCH
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.ASK_NAME
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.CHECK_DUPLICATE
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.CLOSE_SHEET
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.CONFIRM_DELETE
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.DELETE_QUICK_SEARCH
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.INSERT_QUICK_SEARCH
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.LOAD_QUICK_SEARCHES
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.OPEN_LIST
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REFRESH_LIST
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REJECT_EMPTY_NAME
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REJECT_TAKEN_NAME
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REMEMBER_SAVE_PROGRESS
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REMOVE_QUICK_SEARCH
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.RENUMBER_QUICK_SEARCHES
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.REPLACE_LIST
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.RESET_SWIPE
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.SAVE_ORDER
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.SHOW_DUPLICATE
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.SHOW_FAB
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.SHOW_IMAGE_SEARCH_REFUSED
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect.SHOW_README
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class QuickSearchesBridgeTest {
  private val wire = QuickSearchesWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<QuickSearchesRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planQuickSearches(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(19, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val tapped = QuickSearchesRequest(action = QuickSearchesAction.QUICK_SEARCH_TAPPED, mode = 3)
    assertEquals(wire.request("tappedWhatsHot"), rustCbor.encodeToByteArray(tapped).hex())
  }

  @Test
  fun theSheetLoadsAndExplainsItsQuickSearches() {
    assertEquals(listOf(LOAD_QUICK_SEARCHES), effects("sheetShown"))
    assertEquals(listOf(SHOW_README), effects("readmeTapped"))
  }

  @Test
  fun anAddChecksForADuplicateThenAsksForAName() {
    assertEquals(listOf(CHECK_DUPLICATE), effects("addTapped"))
    assertEquals(listOf(SHOW_IMAGE_SEARCH_REFUSED), effects("addTappedImageSearch"))
    assertEquals(listOf(SHOW_DUPLICATE), effects("duplicate"))
    assertEquals(listOf(ASK_NAME), effects("noDuplicate"))
    assertEquals(listOf(REJECT_EMPTY_NAME), effects("nameEmpty"))
    assertEquals(listOf(REJECT_TAKEN_NAME), effects("nameTaken"))
    assertEquals(
      listOf(INSERT_QUICK_SEARCH, APPEND_QUICK_SEARCH, REMEMBER_SAVE_PROGRESS),
      effects("nameAccepted"),
    )
  }

  @Test
  fun aDeleteIsConfirmedFirst() {
    assertEquals(listOf(CONFIRM_DELETE), effects("deleteSwiped"))
    assertEquals(
      listOf(DELETE_QUICK_SEARCH, RENUMBER_QUICK_SEARCHES, REMOVE_QUICK_SEARCH),
      effects("deleteConfirmed"),
    )
    assertEquals(listOf(RESET_SWIPE), effects("deleteCancelled"))
  }

  @Test
  fun aTapOpensTheQuickSearchAndADragSavesTheOrder() {
    assertEquals(listOf(REPLACE_LIST, REFRESH_LIST, SHOW_FAB, CLOSE_SHEET), effects("tapped"))
    assertEquals(listOf(OPEN_LIST, CLOSE_SHEET), effects("tappedWhatsHot"))
    assertEquals(listOf(SAVE_ORDER), effects("dragChanged"))
    assertEquals(emptyList(), effects("dragUnchanged"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badMode", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = QuickSearchesRequest(action = QuickSearchesAction.SHEET_SHOWN)
    fun answer(
      version: Int,
      module: String,
      effects: List<QuickSearchesEffect> = listOf(LOAD_QUICK_SEARCHES),
    ): QuickSearchesCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, QuickSearchesPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planQuickSearches(request, answer(1, "pageActions"))
    }
    assertFailsWith<IllegalArgumentException> {
      planQuickSearches(request, answer(2, "quickSearches"))
    }
    assertFailsWith<IllegalArgumentException> {
      planQuickSearches(request, answer(1, "quickSearches", listOf(SHOW_FAB, SHOW_FAB)))
    }
    assertEquals(
      listOf(LOAD_QUICK_SEARCHES),
      planQuickSearches(request, answer(1, "quickSearches")),
    )
  }
}
