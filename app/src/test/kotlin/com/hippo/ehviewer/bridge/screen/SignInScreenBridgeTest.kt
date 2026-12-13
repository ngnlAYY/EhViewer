package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class SignInScreenBridgeTest {
  private val wire = SignInScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(23, wire.names.size)
    for (name in wire.names) {
      val bytes = decodeHex(wire.request(name))
      val request = rustCbor.decodeFromByteArray<SignInScreenRequest>(bytes)
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(request).hex(), name)
    }
  }

  @Test
  fun aNewScreenRendersWithoutErrorsOrSpinner() {
    val plan =
      planSignInScreen(SignInScreenRequest(action = SignInScreenAction.START), wire::nativeCall)
    assertEquals(
      SignInScreenView(
        showUsernameError = false,
        showPasswordError = false,
        passwordHidden = true,
        progressIndicatorVisible = false,
        busy = false,
        passwordIcon = SignInPasswordIcon.VISIBILITY,
      ),
      plan.view,
    )
    assertTrue(plan.effects.isEmpty())
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      val request = rustCbor.decodeFromByteArray<SignInScreenRequest>(decodeHex(wire.request(name)))
      assertFailsWith<RustFailureException>(name) { planSignInScreen(request, wire::nativeCall) }
    }
  }

  @Test
  fun answersWithTheWrongContractOrEffectShapesAreRejected() {
    val start = SignInScreenRequest(action = SignInScreenAction.START)
    val plan = planSignInScreen(start, wire::nativeCall)
    fun answer(
      module: String,
      vararg effects: SignInScreenEffect,
    ): (java.nio.ByteBuffer, Int) -> ByteArray = { _, _ ->
      rustCbor.encodeToByteArray(
        ApiEnvelope(1, module, SignInScreenPlan(plan.state, plan.view, effects.toList()))
      )
    }
    assertFailsWith<IllegalArgumentException> { planSignInScreen(start, answer("signInFlow")) }
    val malformed =
      listOf(
        SignInScreenEffect(SignInScreenEffectKind.SET_PROGRESS_INDICATOR_VISIBLE),
        SignInScreenEffect(SignInScreenEffectKind.SET_PROGRESS_INDICATOR_VISIBLE, true, 1),
        SignInScreenEffect(SignInScreenEffectKind.REQUEST_PASSWORD_SIGN_IN),
        SignInScreenEffect(SignInScreenEffectKind.REQUEST_GUEST, visible = false, job = 1),
        SignInScreenEffect(SignInScreenEffectKind.SHOW_SIGN_IN_FAILURE),
        SignInScreenEffect(SignInScreenEffectKind.CLEAR_FOCUS, job = 1),
        SignInScreenEffect(SignInScreenEffectKind.OPEN_REGISTRATION, visible = true),
      )
    for (effect in malformed) {
      assertFailsWith<IllegalArgumentException>(effect.toString()) {
        planSignInScreen(start, answer("signInScreen", effect))
      }
    }
    val wellFormed =
      planSignInScreen(
        start,
        answer(
          "signInScreen",
          SignInScreenEffect(SignInScreenEffectKind.SET_PROGRESS_INDICATOR_VISIBLE, visible = true),
          SignInScreenEffect(SignInScreenEffectKind.REQUEST_GUEST, job = 1),
          SignInScreenEffect(SignInScreenEffectKind.NAVIGATE_WEB_VIEW_SIGN_IN),
        ),
      )
    assertEquals(3, wellFormed.effects.size)
    assertNull(wellFormed.effects.last().job)
  }
}
