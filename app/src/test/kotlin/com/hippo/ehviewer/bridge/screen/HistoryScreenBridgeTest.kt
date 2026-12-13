package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class HistoryScreenBridgeTest {
  private val wire = HistoryScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<HistoryScreenRequest>(decodeHex(wire.request(name)))

  private val start = HistoryScreenRequest(action = HistoryScreenAction.START)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(9, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aSearchedKeywordChoosesTheListAndItsEmptyHint() {
    val plan = planHistoryScreen(start, wire::nativeCall)
    assertEquals(HistoryScreenView(emptyHint = HistoryEmptyHint.NO_HISTORY), plan.view)
    val search =
      planHistoryScreen(
        HistoryScreenRequest(
          state = plan.state,
          action = HistoryScreenAction.SEARCH_APPLIED,
          keyword = "Third",
        ),
        wire::nativeCall,
      )
    assertEquals(HistoryScreenView("Third", HistoryEmptyHint.NO_MATCH), search.view)
    assertEquals(listOf(HistoryScreenEffect.REFRESH_LIST), search.effects)
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planHistoryScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractOrAnEmptySearchAreRejected() {
    val plan = planHistoryScreen(start, wire::nativeCall)
    fun answer(
      version: Int,
      module: String,
      answered: HistoryScreenPlan = plan,
    ): HistoryScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, answered))
    }
    assertFailsWith<IllegalArgumentException> {
      planHistoryScreen(start, answer(1, "filterScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planHistoryScreen(start, answer(2, "historyScreen"))
    }
    val emptySearch =
      HistoryScreenPlan(plan.state, HistoryScreenView("", HistoryEmptyHint.NO_MATCH), emptyList())
    assertFailsWith<IllegalArgumentException> {
      planHistoryScreen(start, answer(1, "historyScreen", emptySearch))
    }
    assertEquals(plan.view, planHistoryScreen(start, answer(1, "historyScreen")).view)
  }
}
