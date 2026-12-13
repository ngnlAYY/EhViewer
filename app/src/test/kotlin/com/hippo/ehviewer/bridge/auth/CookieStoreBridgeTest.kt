package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.decodeHex
import com.hippo.ehviewer.bridge.rustCbor
import io.ktor.http.URLDecodeException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class CookieStoreBridgeTest {
  private fun ByteArray.hex() =
    joinToString(separator = "") { it.toUByte().toString(16).padStart(2, '0') }

  @Test
  fun encodesTheRustRequestGoldens() {
    assertEquals(
      RESPONSE_REQUEST_GOLDEN_CBOR_HEX,
      rustCbor
        .encodeToByteArray(
          CookieStoreRequest(kind = CookieStoreKind.RESPONSE, headers = listOf("a=1", "\u001cb=2"))
        )
        .hex(),
    )
    assertEquals(
      SITE_REQUEST_GOLDEN_CBOR_HEX,
      rustCbor
        .encodeToByteArray(CookieStoreRequest(kind = CookieStoreKind.SITE, cookies = MEMBER))
        .hex(),
    )
  }

  @Test
  fun decodesTheRustPlanGoldens() {
    val response =
      rustCbor.decodeFromByteArray<ApiEnvelope<CookieStorePlan>>(
        RESPONSE_PLAN_GOLDEN_CBOR_HEX.decodeHex()
      )
    assertEquals(
      CookieStorePlan(
        kind = CookieStoreKind.RESPONSE,
        writes = listOf("a=1; \$x-enc=RAW"),
        failure =
          CookieFailure(CookieFailureKind.ILLEGAL_ARGUMENT, "Cookie name is not valid: \u001cb"),
      ),
      response.payload,
    )
    val site =
      rustCbor.decodeFromByteArray<ApiEnvelope<CookieStorePlan>>(
        SITE_PLAN_GOLDEN_CBOR_HEX.decodeHex()
      )
    assertEquals(
      SiteCookies(
        signedIn = true,
        memberId = "1234567",
        passHash = "0123abcd",
        igneous = "fedc",
        hathPerks = "m1.m2",
        cloudflareBypassed = true,
      ),
      site.payload?.site,
    )
  }

  @Test
  fun failuresBecomeKtorsExceptions() {
    val illegal = CookieFailure(CookieFailureKind.ILLEGAL_ARGUMENT, "a").toException()
    assertIs<IllegalArgumentException>(illegal)
    assertEquals("a", illegal.message)
    assertIs<NoSuchElementException>(
      CookieFailure(CookieFailureKind.NO_SUCH_ELEMENT, "b").toException()
    )
    val number = CookieFailure(CookieFailureKind.NUMBER_FORMAT, "c").toException()
    assertIs<NumberFormatException>(number)
    assertEquals("c", number.message)
    val decode = CookieFailure(CookieFailureKind.URL_DECODE, "d").toException()
    assertIs<URLDecodeException>(decode)
    assertEquals("d", decode.message)
  }

  private fun respond(
    envelope: ApiEnvelope<CookieStorePlan>
  ): (java.nio.ByteBuffer, Int) -> ByteArray = { _, _ -> rustCbor.encodeToByteArray(envelope) }

  @Test
  fun validatesTheEnvelope() {
    val request = CookieStoreRequest(kind = CookieStoreKind.REQUEST, host = "e-hentai.org")
    val plan = CookieStorePlan(kind = CookieStoreKind.REQUEST, header = "nw=1")
    var seen: CookieStoreRequest? = null
    assertEquals(
      plan,
      planCookieStore(request) { buffer, size ->
        val bytes = ByteArray(size)
        buffer.get(bytes)
        seen = rustCbor.decodeFromByteArray<CookieStoreRequest>(bytes)
        rustCbor.encodeToByteArray(ApiEnvelope(version = 1, module = "cookieStore", payload = plan))
      },
    )
    assertEquals(request, seen)
    assertFailsWith<IllegalArgumentException> {
      planCookieStore(request, respond(ApiEnvelope(version = 1, module = "other", payload = plan)))
    }
    assertFailsWith<IllegalArgumentException> {
      planCookieStore(
        request,
        respond(ApiEnvelope(version = 2, module = "cookieStore", payload = plan)),
      )
    }
    assertFailsWith<IllegalArgumentException> {
      planCookieStore(
        request,
        respond(
          ApiEnvelope(
            version = 1,
            module = "cookieStore",
            payload = plan.copy(kind = CookieStoreKind.SITE),
          )
        ),
      )
    }
    val failure =
      assertFailsWith<RustFailureException> {
        planCookieStore(
          request,
          respond(
            ApiEnvelope(
              version = 1,
              module = "cookieStore",
              error = RustError(RustErrorKind.ERROR, "x"),
            )
          ),
        )
      }
    assertEquals(RustError(RustErrorKind.ERROR, "x"), failure.failure)
    assertFailsWith<IllegalArgumentException> { planCookieStore(request) { _, _ -> ByteArray(0) } }
  }

  private companion object {
    const val MEMBER =
      "ipb_member_id=1234567; ipb_pass_hash=0123abcd; igneous=fedc; hath_perks=m1.m2-a5b6c7; cf_clearance=x.y-z"
    // The Rust goldens in crates/net/src/cookie/store/tests.rs.
    const val RESPONSE_REQUEST_GOLDEN_CBOR_HEX =
      "a36776657273696f6e01646b696e6468726573706f6e736567686561646572738263613d31641c623d32"
    const val RESPONSE_PLAN_GOLDEN_CBOR_HEX =
      "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e6468726573706f6e736566686561646572f666777269746573816f613d313b2024782d656e633d524157676661696c757265a2646b696e646f696c6c6567616c417267756d656e74676d657373616765781c436f6f6b6965206e616d65206973206e6f742076616c69643a201c626473697465f6656572726f72f6"
    const val SITE_REQUEST_GOLDEN_CBOR_HEX =
      "a36776657273696f6e01646b696e64647369746567636f6f6b69657378686970625f6d656d6265725f69643d313233343536373b206970625f706173735f686173683d30313233616263643b2069676e656f75733d666564633b20686174685f7065726b733d6d312e6d322d6135623663373b2063665f636c656172616e63653d782e792d7a"
    const val SITE_PLAN_GOLDEN_CBOR_HEX =
      "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e64647369746566686561646572f66677726974657380676661696c757265f66473697465a6687369676e6564496ef5686d656d626572496467313233343536376870617373486173686830313233616263646769676e656f7573646665646369686174685065726b73656d312e6d3272636c6f7564666c6172654279706173736564f5656572726f72f6"
  }
}
