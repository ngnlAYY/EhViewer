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

class PrivacyScreenBridgeTest {
  private val wire = PrivacyScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<PrivacyScreenRequest>(decodeHex(wire.request(name)))

  private fun plan(action: PrivacyScreenAction, call: PrivacyScreenCall = wire::nativeCall) =
    planPrivacyScreen(PrivacyScreenRequest(action = action), call)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(3, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aTapAsksFirstAndAConfirmationClearsBeforeShowing() {
    assertEquals(
      listOf(PrivacyScreenEffect.CONFIRM_CLEAR),
      plan(PrivacyScreenAction.CLEAR_TAPPED).effects,
    )
    assertEquals(
      listOf(PrivacyScreenEffect.CLEAR_HISTORY, PrivacyScreenEffect.SHOW_CLEARED),
      plan(PrivacyScreenAction.CLEAR_CONFIRMED).effects,
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    assertFailsWith<RustFailureException> {
      planPrivacyScreen(decoded("badVersion"), wire::nativeCall)
    }
  }

  @Test
  fun answersWithAnotherContractAreRejected() {
    val expected = PrivacyScreenPlan(listOf(PrivacyScreenEffect.CONFIRM_CLEAR))
    fun answer(version: Int, module: String): PrivacyScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, expected))
    }
    assertFailsWith<IllegalArgumentException> {
      plan(PrivacyScreenAction.CLEAR_TAPPED, answer(1, "ehScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      plan(PrivacyScreenAction.CLEAR_TAPPED, answer(2, "privacyScreen"))
    }
    assertEquals(
      expected.effects,
      plan(PrivacyScreenAction.CLEAR_TAPPED, answer(1, "privacyScreen")).effects,
    )
  }
}
