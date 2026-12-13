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
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class SessionLifecycleBridgeTest {
  @Test
  fun encodesTheRustGeneratedRequestGoldenFixture() {
    val encoded = rustCbor.encodeToByteArray(goldenRequest())

    assertEquals(V1_REQUEST_GOLDEN_CBOR_HEX, encoded.hex())
    assertEquals(goldenRequest(), rustCbor.decodeFromByteArray(encoded))
  }

  @Test
  fun decodesTheRustGeneratedResponseGoldenFixture() {
    val plan =
      rustCbor
        .decodeFromByteArray<ApiEnvelope<SessionLifecyclePlan>>(
          V1_RESPONSE_GOLDEN_CBOR_HEX.decodeHex()
        )
        .toSessionLifecyclePlan()

    assertEquals(SessionLifecycleMode.AUTHENTICATED, plan.state.mode)
    assertEquals("canonical", plan.state.username)
    assertEquals(SessionGallerySite.EX_HENTAI, plan.site)
    assertEquals(SessionProfileUpdate.set("canonical"), plan.profileUpdate)
    assertFalse(plan.clearCookies)
  }

  @Test
  fun encodesEachRequestAsTheRustTableDoes() {
    assertEquals(SessionLifecycleWire.table.names, SessionLifecycleWire.requests.keys.toList())
    SessionLifecycleWire.requests.forEach { (name, request) ->
      val (snapshot, command) = request
      assertEquals(
        SessionLifecycleWire.table.request(name),
        rustCbor.encodeToByteArray(SessionLifecycleRequest(1, snapshot, command)).hex(),
        name,
      )
    }
  }

  @Test
  fun decodesTheRustPlans() {
    val keep = SessionProfileUpdate.keep()
    assertEquals(
      SessionLifecyclePlan(
        SessionLifecycleState(SessionLifecycleMode.AUTHENTICATED, "reader"),
        SessionGallerySite.EX_HENTAI,
        clearCookies = false,
        profileUpdate = keep,
      ),
      SessionLifecycleWire.plan("restore110"),
    )
    assertEquals(
      nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, clearCookies = true),
      SessionLifecycleWire.plan("restore101"),
    )
    assertEquals(
      nonAuthenticated(SessionLifecycleMode.GUEST, clearCookies = true),
      SessionLifecycleWire.plan("restore100"),
    )
    assertEquals(
      SessionProfileUpdate.set("canonical"),
      SessionLifecycleWire.plan("signIn").profileUpdate,
    )
    assertEquals(keep, SessionLifecycleWire.plan("signInUnknown").profileUpdate)
    val failure =
      assertFailsWith<RustFailureException> { SessionLifecycleWire.plan("signInWithoutCookies") }
    assertEquals(RustErrorKind.NEED_LOGIN, failure.failure.kind)
    assertEquals(
      nonAuthenticated(SessionLifecycleMode.GUEST, clearCookies = true),
      SessionLifecycleWire.plan("enterGuest"),
    )
    assertEquals(
      nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, clearCookies = true),
      SessionLifecycleWire.plan("signOut"),
    )
  }

  @Test
  fun invokesTheSelectedNativeBoundaryWithOnlySanitizedFacts() {
    val request = goldenRequest()
    val expected =
      SessionLifecyclePlan(
        SessionLifecycleState(SessionLifecycleMode.AUTHENTICATED, "canonical"),
        SessionGallerySite.EX_HENTAI,
        clearCookies = false,
        profileUpdate = SessionProfileUpdate.set("canonical"),
      )
    val response = rustCbor.encodeToByteArray(successEnvelope(expected))
    var invocationCount = 0

    val actual =
      planSessionLifecycle(request.snapshot, request.command) { requestBuffer, size, output ->
        invocationCount++
        val requestBytes = ByteArray(size)
        requestBuffer.get(requestBytes)
        assertEquals(request, rustCbor.decodeFromByteArray(requestBytes))
        output.put(response)
        response.size
      }

    assertEquals(1, invocationCount)
    assertEquals(expected, actual)
    assertFailsWith<IllegalArgumentException> {
      planSessionLifecycle(request.snapshot, request.command) { _, _, _ -> 0 }
    }
    assertFailsWith<IllegalArgumentException> {
      planSessionLifecycle(request.snapshot, request.command) { _, _, output ->
        output.capacity() + 1
      }
    }
  }

  @Test
  fun rejectsTypedFailuresAndUnsupportedEnvelopes() {
    val plan = nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, true)
    val failure = RustError(RustErrorKind.NEED_LOGIN)
    val error =
      assertFailsWith<RustFailureException> {
        ApiEnvelope<SessionLifecyclePlan>(version = 1, module = "sessionLifecycle", error = failure)
          .toSessionLifecyclePlan()
      }
    assertEquals(failure, error.failure)
    assertFailsWith<IllegalArgumentException> {
      ApiEnvelope(version = 2, module = "sessionLifecycle", payload = plan).toSessionLifecyclePlan()
    }
    assertFailsWith<IllegalArgumentException> {
      ApiEnvelope(version = 1, module = "sessionPolicy", payload = plan).toSessionLifecyclePlan()
    }
  }

  @Test
  fun taggedUnionConstructorsRejectInvalidShapes() {
    assertFailsWith<IllegalArgumentException> {
      SessionLifecycleState(SessionLifecycleMode.GUEST, "reader")
    }
    assertFailsWith<IllegalArgumentException> {
      SessionLifecyclePlan(
        state = SessionLifecycleState(SessionLifecycleMode.AUTHENTICATED, "reader"),
        site = SessionGallerySite.PUBLIC,
        clearCookies = true,
        profileUpdate = SessionProfileUpdate.keep(),
      )
    }
    assertFailsWith<IllegalArgumentException> {
      SessionLifecyclePlan(
        state = SessionLifecycleState(SessionLifecycleMode.GUEST),
        site = SessionGallerySite.EX_HENTAI,
        clearCookies = true,
        profileUpdate = SessionProfileUpdate.clear(),
      )
    }

    assertNull(SessionProfileUpdate.keep().username)
    assertNull(SessionProfileUpdate.clear().username)
    assertEquals("reader", SessionProfileUpdate.set("reader").username)
    assertTrue(SessionLifecycleCommand.restore().site == null)
  }

  private fun goldenRequest() =
    SessionLifecycleRequest(
      version = 1,
      snapshot =
        SessionLifecycleSnapshot(
          hasAuthCookies = true,
          storedSignedIn = false,
          signInRequired = true,
          username = "reader",
          site = SessionGallerySite.EX_HENTAI,
        ),
      command = SessionLifecycleCommand.signInSucceeded("canonical", SessionGallerySite.EX_HENTAI),
    )

  private fun nonAuthenticated(mode: SessionLifecycleMode, clearCookies: Boolean) =
    SessionLifecyclePlan(
      state = SessionLifecycleState(mode),
      site = SessionGallerySite.PUBLIC,
      clearCookies = clearCookies,
      profileUpdate = SessionProfileUpdate.clear(),
    )

  private fun successEnvelope(plan: SessionLifecyclePlan) =
    ApiEnvelope(version = 1, module = "sessionLifecycle", payload = plan)

  private companion object {
    const val V1_REQUEST_GOLDEN_CBOR_HEX =
      "a36776657273696f6e0168736e617073686f74a56e68617341757468436f6f6b696573f56e" +
        "73746f7265645369676e6564496ef46e7369676e496e5265717569726564f568757365726e61" +
        "6d6566726561646572647369746568657848656e74616967636f6d6d616e64a3646b696e646f" +
        "7369676e496e53756363656564656468757365726e616d656963616e6f6e6963616c64736974" +
        "6568657848656e746169"

    const val V1_RESPONSE_GOLDEN_CBOR_HEX =
      "a46776657273696f6e01666d6f64756c657073657373696f6e4c6966656379636c65677061" +
        "796c6f6164a4657374617465a2646d6f64656d61757468656e7469636174656468757365726e" +
        "616d656963616e6f6e6963616c647369746568657848656e7461696c636c656172436f6f6b69" +
        "6573f46d70726f66696c65557064617465a2646b696e646373657468757365726e616d656963" +
        "616e6f6e6963616c656572726f72f6"
  }
}
