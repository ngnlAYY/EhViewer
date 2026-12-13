package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ExchangeBridgeTest {
  @Test
  fun encodesEachRequestAsTheRustTableDoes() {
    assertEquals(ExchangeWire.table.names, ExchangeWire.requests.keys.toList())
    ExchangeWire.requests.forEach { (name, request) ->
      assertEquals(
        ExchangeWire.table.request(name),
        rustCbor.encodeToByteArray(request).hex(),
        name,
      )
    }
  }

  @Test
  fun decodesTheRustPlans() {
    assertEquals(
      ExchangePlan(
        kind = ExchangeKind.ORIGINAL_IMAGE,
        method = ExchangeMethod.GET,
        url = "https://e-hentai.org/fullimg/12/1/x/a.jpg",
        referer = "https://e-hentai.org/s/abc/12-1",
        followRedirects = false,
        attempts = 1,
      ),
      ExchangeWire.plan("originalImage"),
    )
    assertEquals(2, ExchangeWire.plan("userConfigEx").attempts)
    val signIn = ExchangeWire.plan("signIn")
    assertEquals(ExchangeMethod.POST, signIn.method)
    assertEquals(
      listOf("referer", "b", "bt", "UserName", "PassWord", "CookieDate"),
      signIn.form.map { it.name },
    )
    assertEquals(
      listOf(null, null, null, ExchangeCredential.USERNAME, ExchangeCredential.PASSWORD, null),
      signIn.form.map { it.credential },
    )
  }

  @Test
  fun credentialsFillOnlyTheirFields() {
    val field = ExchangeField("b", "x")
    assertEquals("x", field.value(null, null))
    val user = ExchangeField("UserName", "", ExchangeCredential.USERNAME)
    val password = ExchangeField("PassWord", "", ExchangeCredential.PASSWORD)
    assertEquals("u", user.value("u", "p"))
    assertEquals("p", password.value("u", "p"))
    assertFailsWith<IllegalArgumentException> { user.value(null, "p") }
    assertFailsWith<IllegalArgumentException> { password.value("u", null) }
  }

  private fun respond(envelope: ApiEnvelope<ExchangePlan>): (ByteBuffer, Int) -> ByteArray =
    { _, _ ->
      rustCbor.encodeToByteArray(envelope)
    }

  @Test
  fun validatesTheEnvelope() {
    val request = ExchangeWire.requests.getValue("home")
    val plan =
      ExchangePlan(
        kind = ExchangeKind.HOME,
        method = ExchangeMethod.GET,
        url = "https://e-hentai.org/home.php",
        followRedirects = true,
        attempts = 1,
      )
    var seen: ExchangeRequest? = null
    assertEquals(
      plan,
      planExchange(request) { buffer, size ->
        val bytes = ByteArray(size)
        buffer.get(bytes)
        seen = rustCbor.decodeFromByteArray<ExchangeRequest>(bytes)
        rustCbor.encodeToByteArray(ApiEnvelope(version = 1, module = "exchange", payload = plan))
      },
    )
    assertEquals(request, seen)
    for (bad in
      listOf(
        ApiEnvelope(version = 1, module = "other", payload = plan),
        ApiEnvelope(version = 2, module = "exchange", payload = plan),
        ApiEnvelope(
          version = 1,
          module = "exchange",
          payload = plan.copy(kind = ExchangeKind.FUNDS),
        ),
        ApiEnvelope(version = 1, module = "exchange", payload = plan.copy(attempts = 0)),
      )) {
      assertFailsWith<IllegalArgumentException> { planExchange(request, respond(bad)) }
    }
    val failure =
      assertFailsWith<RustFailureException> {
        planExchange(
          request,
          respond(
            ApiEnvelope(
              version = 1,
              module = "exchange",
              error = RustError(RustErrorKind.ERROR, "x"),
            )
          ),
        )
      }
    assertEquals(RustError(RustErrorKind.ERROR, "x"), failure.failure)
  }
}
