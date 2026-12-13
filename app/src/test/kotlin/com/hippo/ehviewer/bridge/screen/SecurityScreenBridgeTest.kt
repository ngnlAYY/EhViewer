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

class SecurityScreenBridgeTest {
  private val wire = SecurityScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<SecurityScreenRequest>(decodeHex(wire.request(name)))

  private val start =
    SecurityScreenRequest(action = SecurityScreenAction.START, security = true, now = T0)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(17, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aClosedLockStartsAnAuthenticationWhenFocused() {
    val plan = planSecurityScreen(start, wire::nativeCall)
    assertEquals(SecurityScreenView(locked = true), plan.view)
    val focused =
      planSecurityScreen(
        SecurityScreenRequest(state = plan.state, action = SecurityScreenAction.WINDOW_FOCUSED),
        wire::nativeCall,
      )
    assertEquals(listOf(SecurityScreenEffect.LAUNCH_AUTHENTICATION), focused.effects)
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planSecurityScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractAreRejected() {
    val plan = planSecurityScreen(start, wire::nativeCall)
    fun answer(version: Int, module: String, payload: SecurityScreenPlan?): SecurityScreenCall =
      { _, _ ->
        rustCbor.encodeToByteArray(ApiEnvelope(version, module, payload))
      }
    assertFailsWith<IllegalArgumentException> {
      planSecurityScreen(start, answer(1, "progressScreen", plan))
    }
    assertFailsWith<IllegalArgumentException> {
      planSecurityScreen(start, answer(2, "securityScreen", plan))
    }
    // An envelope with neither a payload nor an error fails before the contract check.
    assertFailsWith<IllegalArgumentException> {
      planSecurityScreen(start, answer(1, "securityScreen", null))
    }
    assertEquals(plan.view, planSecurityScreen(start, answer(1, "securityScreen", plan)).view)
  }

  private companion object {
    const val T0 = 1_000_000_000L
  }
}
