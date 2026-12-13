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

class SearchBarScreenBridgeTest {
  private val wire = SearchBarScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<SearchBarRequest>(decodeHex(wire.request(name)))

  private val start = SearchBarRequest(action = SearchBarAction.START, localSearch = true)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(19, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aTextAsksForItsSuggestionsAndTheirRowsShow() {
    val plan = planSearchBar(start, wire::nativeCall)
    assertEquals(SearchBarView(), plan.view)
    val typed =
      planSearchBar(
        SearchBarRequest(state = plan.state, action = SearchBarAction.TEXT_CHANGED, text = "al"),
        wire::nativeCall,
      )
    assertEquals(
      listOf(SearchBarEffect(SearchBarEffectKind.LOAD_SUGGESTIONS, "al", limit = 128, term = "al")),
      typed.effects,
    )
    val shown = planSearchBar(decoded("local2"), wire::nativeCall)
    assertEquals(
      listOf(
        SearchBarRow("alpine", canDelete = true),
        SearchBarRow("alpha", canDelete = true),
        SearchBarRow("artist:alan"),
        SearchBarRow("female:alpha"),
      ),
      shown.view.rows,
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planSearchBar(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractOrEffectShapeAreRejected() {
    val plan = planSearchBar(start, wire::nativeCall)
    fun answer(
      version: Int,
      module: String,
      effects: List<SearchBarEffect> = emptyList(),
    ): SearchBarCall = { _, _ ->
      rustCbor.encodeToByteArray(
        ApiEnvelope(version, module, SearchBarPlan(plan.state, plan.view, effects))
      )
    }
    assertFailsWith<IllegalArgumentException> { planSearchBar(start, answer(1, "historyScreen")) }
    assertFailsWith<IllegalArgumentException> { planSearchBar(start, answer(2, "searchBarScreen")) }
    for (effect in
      listOf(
        SearchBarEffect(SearchBarEffectKind.LOAD_SUGGESTIONS, "al"),
        SearchBarEffect(SearchBarEffectKind.RUN_PROVIDED),
        SearchBarEffect(SearchBarEffectKind.COLLAPSE, "al"),
        SearchBarEffect(SearchBarEffectKind.SET_TEXT),
        SearchBarEffect(SearchBarEffectKind.APPLY_SEARCH, "al", index = 0),
      )) {
      assertFailsWith<IllegalArgumentException>(effect.toString()) {
        planSearchBar(start, answer(1, "searchBarScreen", listOf(effect)))
      }
    }
    assertEquals(plan.view, planSearchBar(start, answer(1, "searchBarScreen")).view)
  }
}
