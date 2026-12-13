package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ProgressScreenBridgeTest {
  private val wire = ProgressScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<ProgressScreenRequest>(decodeHex(wire.request(name)))

  private val start =
    ProgressScreenRequest(
      action = ProgressScreenAction.START,
      gid = 2_000_000L,
      token = "0123456789",
      page = 3,
    )

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(26, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aNewScreenShowsTheSpinnerAndAsksForTheTokenOnceLaunched() {
    val plan = planProgressScreen(start, wire::nativeCall)
    assertEquals(ProgressScreenView(), plan.view)
    assertTrue(plan.effects.isEmpty())
    val launched =
      planProgressScreen(
        ProgressScreenRequest(
          state = plan.state,
          action = ProgressScreenAction.LAUNCHED,
          message = "Something wrong happened",
        ),
        wire::nativeCall,
      )
    assertEquals(
      listOf(ProgressScreenEffect(ProgressScreenEffectKind.REQUEST_TOKEN, 1)),
      launched.effects,
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planProgressScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithAnotherContractAreRejected() {
    val plan = planProgressScreen(start, wire::nativeCall)
    fun answer(version: Int, module: String): ProgressScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
    }
    assertFailsWith<IllegalArgumentException> {
      planProgressScreen(start, answer(1, "signInScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planProgressScreen(start, answer(2, "progressScreen"))
    }
    assertEquals(plan.view, planProgressScreen(start, answer(1, "progressScreen")).view)
  }
}
