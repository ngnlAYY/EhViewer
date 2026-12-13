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

class FilterScreenBridgeTest {
  private val wire = FilterScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<FilterScreenRequest>(decodeHex(wire.request(name)))

  private val start = FilterScreenRequest(action = FilterScreenAction.START)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(24, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aNewScreenLoadsTheStoreBeforeShowingTheList() {
    val plan = planFilterScreen(start, wire::nativeCall)
    assertEquals(FilterScreenView(loaded = false), plan.view)
    val launched =
      planFilterScreen(
        FilterScreenRequest(state = plan.state, action = FilterScreenAction.LAUNCHED),
        wire::nativeCall,
      )
    assertEquals(listOf(FilterScreenEffect.LOAD_FILTERS), launched.effects)
    val loaded = planFilterScreen(decoded("load2"), wire::nativeCall).view
    assertEquals(
      listOf(
        FilterScreenMode.TITLE,
        FilterScreenMode.UPLOADER,
        FilterScreenMode.TAG,
        FilterScreenMode.COMMENTER,
      ),
      loaded.groups.map { it.mode },
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planFilterScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractAreRejected() {
    val plan = planFilterScreen(start, wire::nativeCall)
    fun answer(version: Int, module: String): FilterScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
    }
    assertFailsWith<IllegalArgumentException> { planFilterScreen(start, answer(1, "signInScreen")) }
    assertFailsWith<IllegalArgumentException> { planFilterScreen(start, answer(2, "filterScreen")) }
    assertEquals(plan.view, planFilterScreen(start, answer(1, "filterScreen")).view)
  }
}
