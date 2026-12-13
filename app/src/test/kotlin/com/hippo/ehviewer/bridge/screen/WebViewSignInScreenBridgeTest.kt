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

class WebViewSignInScreenBridgeTest {
  private val wire = WebViewSignInScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<WebViewSignInScreenRequest>(decodeHex(wire.request(name)))

  private val start = WebViewSignInScreenRequest(action = WebViewSignInScreenAction.START)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(17, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aNewScreenBeginsTheAttemptBeforeShowingTheWebView() {
    val plan = planWebViewSignInScreen(start, wire::nativeCall)
    assertEquals(WebViewSignInScreenView(showWebView = false), plan.view)
    val launched =
      planWebViewSignInScreen(
        WebViewSignInScreenRequest(state = plan.state, action = WebViewSignInScreenAction.LAUNCHED),
        wire::nativeCall,
      )
    assertEquals(listOf(WebViewSignInScreenEffect.BEGIN_SIGN_IN), launched.effects)
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planWebViewSignInScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractAreRejected() {
    val plan = planWebViewSignInScreen(start, wire::nativeCall)
    fun answer(version: Int, module: String): WebViewSignInScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
    }
    assertFailsWith<IllegalArgumentException> {
      planWebViewSignInScreen(start, answer(1, "signInScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planWebViewSignInScreen(start, answer(2, "webViewSignInScreen"))
    }
    assertEquals(plan.view, planWebViewSignInScreen(start, answer(1, "webViewSignInScreen")).view)
  }
}
