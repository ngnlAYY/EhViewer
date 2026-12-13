package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.decodeHex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class SessionPolicyBridgeTest {
  @Test
  fun encodesTheRustGeneratedRequestGoldenFixture() {
    val request = SessionFailureRequest(version = 1, snapshot = goldenSnapshot())

    assertEquals(V1_REQUEST_GOLDEN_CBOR_HEX, rustCbor.encodeToByteArray(request).hex())
  }

  @Test
  fun decodesTheRustGeneratedResponseGoldenFixture() {
    val plan =
      rustCbor
        .decodeFromByteArray<ApiEnvelope<SessionFailurePlan>>(
          V1_RESPONSE_GOLDEN_CBOR_HEX.decodeHex()
        )
        .toSessionFailurePlan()

    assertEquals(SessionFailureDecisionKind.DOMAIN, plan.decision.kind)
    assertEquals(RustError(RustErrorKind.NEED_LOGIN), plan.decision.error)
  }

  @Test
  fun encodesEachSnapshotAsTheRustTableDoes() {
    assertEquals(SessionPolicyWire.table.names, SessionPolicyWire.snapshots.keys.toList())
    SessionPolicyWire.snapshots.forEach { (name, snapshot) ->
      assertEquals(
        SessionPolicyWire.table.request(name),
        rustCbor.encodeToByteArray(SessionFailureRequest(version = 1, snapshot = snapshot)).hex(),
        name,
      )
    }
  }

  @Test
  fun decodesTheRustDecisions() {
    val kinds =
      SessionPolicyWire.snapshots.keys.associateWith { SessionPolicyWire.classify(it).kind }
    assertEquals(
      mapOf(
        "challenge" to SessionFailureDecisionKind.CLOUDFLARE_CHALLENGE,
        "managed" to SessionFailureDecisionKind.RETHROW,
        "emptyPublic" to SessionFailureDecisionKind.EMPTY_BODY_IP_BANNED,
        "emptyForums" to SessionFailureDecisionKind.EMPTY_BODY_IP_BANNED,
        "emptyEx" to SessionFailureDecisionKind.EMPTY_BODY_IP_BANNED,
        "unavailable" to SessionFailureDecisionKind.DOMAIN,
        "statusBeforeDomain" to SessionFailureDecisionKind.HTTP_STATUS,
        "redirect" to SessionFailureDecisionKind.HTTP_STATUS,
        "domain" to SessionFailureDecisionKind.DOMAIN,
        "nonHtml" to SessionFailureDecisionKind.NON_HTML_TEXT_IP_BANNED,
        "parse" to SessionFailureDecisionKind.PARSE_FAILURE,
        "rethrow" to SessionFailureDecisionKind.RETHROW,
      ),
      kinds,
    )
    assertEquals(SessionGallerySite.PUBLIC, SessionPolicyWire.classify("emptyForums").site)
    assertEquals(SessionGallerySite.EX_HENTAI, SessionPolicyWire.classify("emptyEx").site)
    assertEquals(
      RustError(RustErrorKind.GALLERY_UNAVAILABLE, "removed"),
      SessionPolicyWire.classify("unavailable").error,
    )
  }

  @Test
  fun invokesTheSelectedNativeBoundaryWithOnlyTheFacts() {
    val snapshot = goldenSnapshot()
    val expected =
      SessionFailurePlan(
        SessionFailureDecision(
          kind = SessionFailureDecisionKind.DOMAIN,
          error = RustError(RustErrorKind.NEED_LOGIN),
        )
      )
    val response =
      rustCbor.encodeToByteArray(
        ApiEnvelope(version = 1, module = "sessionPolicy", payload = expected)
      )
    var invocationCount = 0

    val actual =
      classifySessionFailure(snapshot) { requestBuffer, requestSize, responseBuffer ->
        invocationCount++
        val requestBytes = ByteArray(requestSize)
        requestBuffer.get(requestBytes)
        val decoded = rustCbor.decodeFromByteArray<SessionFailureRequest>(requestBytes)
        assertEquals(snapshot, decoded.snapshot)
        responseBuffer.put(response)
        response.size
      }

    assertEquals(1, invocationCount)
    assertEquals(expected, actual)
    assertFailsWith<IllegalArgumentException> {
      classifySessionFailure(snapshot) { _, _, _ -> 0 }
    }
    assertFailsWith<IllegalArgumentException> {
      classifySessionFailure(snapshot) { _, _, output -> output.capacity() + 1 }
    }
  }

  @Test
  fun rejectsWrongEnvelopesAndTypedFailures() {
    val plan = SessionFailurePlan(SessionFailureDecision(SessionFailureDecisionKind.RETHROW))
    assertEquals(
      plan,
      ApiEnvelope(version = 1, module = "sessionPolicy", payload = plan).toSessionFailurePlan(),
    )
    assertFailsWith<IllegalArgumentException> {
      ApiEnvelope(version = 2, module = "sessionPolicy", payload = plan).toSessionFailurePlan()
    }
    assertFailsWith<IllegalArgumentException> {
      ApiEnvelope(version = 1, module = "auth", payload = plan).toSessionFailurePlan()
    }
    val failure = RustError(RustErrorKind.ERROR, "invalid session facts")
    val error =
      assertFailsWith<RustFailureException> {
        ApiEnvelope<SessionFailurePlan>(version = 1, module = "sessionPolicy", error = failure)
          .toSessionFailurePlan()
      }
    assertEquals(failure, error.failure)
    assertFailsWith<IllegalArgumentException> {
      ApiEnvelope<SessionFailurePlan>(version = 1, module = "sessionPolicy").toSessionFailurePlan()
    }
  }

  @Test
  fun taggedUnionsKeepTheirShape() {
    assertFailsWith<IllegalArgumentException> {
      SessionFailureDecision(SessionFailureDecisionKind.EMPTY_BODY_IP_BANNED)
    }
    assertFailsWith<IllegalArgumentException> {
      SessionFailureDecision(SessionFailureDecisionKind.DOMAIN)
    }
    assertFailsWith<IllegalArgumentException> {
      SessionFailureDecision(
        SessionFailureDecisionKind.RETHROW,
        site = SessionGallerySite.PUBLIC,
      )
    }
    assertEquals(true, SessionFailureSource.parse(nonHtmlText = true).nonHtmlText)
    assertEquals(SessionFailureSourceKind.OTHER, SessionFailureSource.other().kind)
  }

  private fun goldenSnapshot() =
    SessionFailureSnapshot(
      host = "exhentai.org",
      emptyBody = false,
      domainError = RustError(RustErrorKind.NEED_LOGIN),
      httpStatus = 200,
      source = SessionFailureSource.parse(nonHtmlText = false),
    )

  private companion object {
    const val V1_REQUEST_GOLDEN_CBOR_HEX =
      "a26776657273696f6e0168736e617073686f74a564686f73746c657868656e7461692e6f7267" +
        "69656d707479426f6479f46b646f6d61696e4572726f72a1646b696e64696e6565644c6f6769" +
        "6e6a6874747053746174757318c866736f75726365a2646b696e646570617273656b6e6f6e48" +
        "746d6c54657874f4"

    const val V1_RESPONSE_GOLDEN_CBOR_HEX =
      "a46776657273696f6e01666d6f64756c656d73657373696f6e506f6c696379677061796c6f" +
        "6164a1686465636973696f6ea2646b696e6466646f6d61696e656572726f72a1646b696e6469" +
        "6e6565644c6f67696e656572726f72f6"
  }
}
