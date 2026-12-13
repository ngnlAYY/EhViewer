package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.SelectionEffect.CHECK_ITEM
import com.hippo.ehviewer.bridge.screen.SelectionEffect.CHECK_LOADED
import com.hippo.ehviewer.bridge.screen.SelectionEffect.CLEAR_SELECTION
import com.hippo.ehviewer.bridge.screen.SelectionEffect.CLOSE_MENU
import com.hippo.ehviewer.bridge.screen.SelectionEffect.LOCK_DRAWER
import com.hippo.ehviewer.bridge.screen.SelectionEffect.OFFER_LIST_ACTIONS
import com.hippo.ehviewer.bridge.screen.SelectionEffect.OFFER_SELECTION_ACTIONS
import com.hippo.ehviewer.bridge.screen.SelectionEffect.OPEN_ITEM
import com.hippo.ehviewer.bridge.screen.SelectionEffect.OPEN_MENU
import com.hippo.ehviewer.bridge.screen.SelectionEffect.PIN_MENU
import com.hippo.ehviewer.bridge.screen.SelectionEffect.UNCHECK_ITEM
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ListSelectionBridgeTest {
  private val wire = ListSelectionWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<SelectionRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planListSelection(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(12, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val tapped =
      SelectionRequest(action = SelectionAction.ITEM_TAPPED, selecting = true, checked = true)
    assertEquals(wire.request("tappedChecked"), rustCbor.encodeToByteArray(tapped).hex())
    val opened = SelectionRequest(action = SelectionAction.MENU_TOGGLED, expanded = true)
    assertEquals(wire.request("menuOpened"), rustCbor.encodeToByteArray(opened).hex())
  }

  @Test
  fun aTapOpensAnItemUnlessTheListIsSelecting() {
    assertEquals(listOf(OPEN_ITEM), effects("tapped"))
    assertEquals(listOf(CHECK_ITEM), effects("tappedSelecting"))
    assertEquals(listOf(UNCHECK_ITEM), effects("tappedChecked"))
    assertEquals(listOf(CHECK_ITEM), effects("longPressed"))
    assertEquals(listOf(CHECK_LOADED), effects("selectAll"))
  }

  @Test
  fun theMainActionButtonClearsTheSelection() {
    assertEquals(listOf(OPEN_MENU, CLEAR_SELECTION), effects("menuOpened"))
    assertEquals(listOf(CLOSE_MENU, CLEAR_SELECTION), effects("menuClosed"))
  }

  @Test
  fun aSelectionPinsTheMenuAndLocksTheDrawer() {
    assertEquals(listOf(PIN_MENU, OFFER_SELECTION_ACTIONS, LOCK_DRAWER), effects("shownSelecting"))
    assertEquals(listOf(OFFER_LIST_ACTIONS), effects("shown"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badChecked", "badFact")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = SelectionRequest(action = SelectionAction.ITEM_LONG_PRESSED)
    fun answer(
      version: Int,
      module: String,
      effects: List<SelectionEffect> = listOf(CHECK_ITEM),
    ): ListSelectionCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, SelectionPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planListSelection(request, answer(1, "listPaging"))
    }
    assertFailsWith<IllegalArgumentException> {
      planListSelection(request, answer(2, "listSelection"))
    }
    assertFailsWith<IllegalArgumentException> {
      planListSelection(request, answer(1, "listSelection", listOf(CHECK_ITEM, CHECK_ITEM)))
    }
    assertEquals(listOf(CHECK_ITEM), planListSelection(request, answer(1, "listSelection")))
  }
}
