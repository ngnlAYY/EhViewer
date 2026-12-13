package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class HttpDefaultsBridgeTest {
  private fun ByteArray.hex() =
    joinToString(separator = "") { it.toUByte().toString(16).padStart(2, '0') }

  private fun request(
    desktopSite: Boolean = false,
    hasAccept: Boolean = false,
    acceptLanguage: List<String>? = null,
  ) =
    HttpDefaultsRequest(
      kind = HttpDefaultsKind.REQUEST,
      webViewVersion = WEB_VIEW,
      desktopSite = desktopSite,
      hasAccept = hasAccept,
      acceptLanguage = acceptLanguage,
    )

  private val requests =
    mapOf(
      "mobile" to request(),
      "desktop" to request(desktopSite = true),
      "accept" to request(hasAccept = true),
      "language" to request(acceptLanguage = listOf("fr-FR")),
      "languageDefault" to request(acceptLanguage = listOf(ACCEPT_LANGUAGE)),
      "languageEmpty" to request(acceptLanguage = emptyList()),
      "webView" to HttpDefaultsRequest(kind = HttpDefaultsKind.WEB_VIEW, webViewVersion = WEB_VIEW),
      "client" to HttpDefaultsRequest(kind = HttpDefaultsKind.CLIENT),
      "transfer" to HttpDefaultsRequest(kind = HttpDefaultsKind.TRANSFER),
    )

  @Test
  fun encodesEachRequestAsTheRustTableDoes() {
    assertEquals(HttpDefaultsWire.names, requests.keys.toList())
    requests.forEach { (name, request) ->
      assertEquals(HttpDefaultsWire.request(name), rustCbor.encodeToByteArray(request).hex(), name)
    }
  }

  @Test
  fun decodesTheRustPlans() {
    val plan = HttpDefaultsWire.plan
    assertEquals(
      listOf(
        HeaderEdit(HeaderOp.APPEND, "Accept", listOf(ACCEPT)),
        HeaderEdit(HeaderOp.APPEND, "Accept-Language", listOf(ACCEPT_LANGUAGE)),
        HeaderEdit(HeaderOp.SET, "User-Agent", listOf(MOBILE)),
      ),
      plan(requests.getValue("mobile")).edits,
    )
    assertEquals(
      listOf(
        HeaderEdit(HeaderOp.APPEND, "Accept", listOf(ACCEPT)),
        HeaderEdit(HeaderOp.REPLACE, "Accept-Language", listOf("fr-FR", ACCEPT_LANGUAGE)),
        HeaderEdit(HeaderOp.SET, "User-Agent", listOf(MOBILE)),
      ),
      plan(requests.getValue("language")).edits,
    )
    assertEquals(
      listOf(
        HeaderEdit(HeaderOp.APPEND, "Accept-Language", listOf(ACCEPT_LANGUAGE)),
        HeaderEdit(HeaderOp.SET, "User-Agent", listOf(MOBILE)),
      ),
      plan(requests.getValue("accept")).edits,
    )
    assertEquals(
      HeaderEdit(HeaderOp.SET, "User-Agent", listOf(DESKTOP)),
      plan(requests.getValue("desktop")).edits.last(),
    )
    assertEquals(MOBILE, planWebViewUserAgent(WEB_VIEW, plan))
    assertEquals(Timeouts(requestMillis = 10_000), planTimeouts(HttpDefaultsKind.CLIENT, plan))
    assertEquals(Timeouts(), planTimeouts(HttpDefaultsKind.TRANSFER, plan))
  }

  private fun respond(envelope: ApiEnvelope<HttpDefaultsPlan>): (ByteBuffer, Int) -> ByteArray =
    { _, _ ->
      rustCbor.encodeToByteArray(envelope)
    }

  @Test
  fun validatesTheEnvelope() {
    val request = HttpDefaultsRequest(kind = HttpDefaultsKind.CLIENT)
    val plan = HttpDefaultsPlan(kind = HttpDefaultsKind.CLIENT, timeouts = Timeouts(1, 2, 3))
    var seen: HttpDefaultsRequest? = null
    assertEquals(
      plan,
      planHttpDefaults(request) { buffer, size ->
        val bytes = ByteArray(size)
        buffer.get(bytes)
        seen = rustCbor.decodeFromByteArray<HttpDefaultsRequest>(bytes)
        rustCbor.encodeToByteArray(
          ApiEnvelope(version = 1, module = "httpDefaults", payload = plan)
        )
      },
    )
    assertEquals(request, seen)
    assertFailsWith<IllegalArgumentException> {
      planHttpDefaults(request, respond(ApiEnvelope(version = 1, module = "other", payload = plan)))
    }
    assertFailsWith<IllegalArgumentException> {
      planHttpDefaults(
        request,
        respond(ApiEnvelope(version = 2, module = "httpDefaults", payload = plan)),
      )
    }
    assertFailsWith<IllegalArgumentException> {
      planHttpDefaults(
        request,
        respond(
          ApiEnvelope(
            version = 1,
            module = "httpDefaults",
            payload = plan.copy(kind = HttpDefaultsKind.TRANSFER),
          )
        ),
      )
    }
    assertFailsWith<IllegalArgumentException> {
      planHttpDefaults(request, respond(ApiEnvelope(version = 1, module = "httpDefaults")))
    }
    val failure =
      assertFailsWith<RustFailureException> {
        planHttpDefaults(
          request,
          respond(
            ApiEnvelope(
              version = 1,
              module = "httpDefaults",
              error = RustError(RustErrorKind.ERROR, "x"),
            )
          ),
        )
      }
    assertEquals(RustError(RustErrorKind.ERROR, "x"), failure.failure)
  }

  @Test
  fun helpersRequireTheirResult() {
    val empty: (HttpDefaultsRequest) -> HttpDefaultsPlan = { HttpDefaultsPlan(kind = it.kind) }
    assertFailsWith<IllegalStateException> { planWebViewUserAgent(WEB_VIEW, empty) }
    assertFailsWith<IllegalStateException> { planTimeouts(HttpDefaultsKind.CLIENT, empty) }
    assertFailsWith<IllegalArgumentException> { planTimeouts(HttpDefaultsKind.REQUEST, empty) }
  }

  companion object {
    const val WEB_VIEW = "131.0.6778.135"
    const val ACCEPT =
      "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7"
    const val ACCEPT_LANGUAGE = "en-US,en;q=0.9"
    const val MOBILE =
      "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"
    const val DESKTOP =
      "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
  }
}
