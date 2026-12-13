package com.hippo.ehviewer.bridge.auth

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
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class SignInFlowBridgeTest {
  private val call = SignInFlowWire.table::nativeCall

  @Test
  fun encodesEachRequestAsTheRustTableDoes() {
    assertEquals(SignInFlowWire.table.names, SignInFlowWire.requests.keys.toList())
    SignInFlowWire.requests.forEach { (name, request) ->
      assertEquals(
        SignInFlowWire.table.request(name),
        rustCbor.encodeToByteArray(request).hex(),
        name,
      )
    }
  }

  @Test
  fun decodesTheRustPlans() {
    assertEquals(
      listOf(
        SignInFollowUpStep(
          SignInFollowUpRequest.PROFILE,
          null,
          flushCookies = false,
          probe = false,
        ),
        SignInFollowUpStep(SignInFollowUpRequest.NEWS, null, flushCookies = false, probe = false),
        SignInFollowUpStep(
          SignInFollowUpRequest.USER_CONFIG,
          SessionGallerySite.PUBLIC,
          flushCookies = true,
          probe = false,
        ),
        SignInFollowUpStep(
          SignInFollowUpRequest.USER_CONFIG,
          SessionGallerySite.EX_HENTAI,
          flushCookies = true,
          probe = true,
        ),
      ),
      planSignInFollowUp(call),
    )
    assertEquals(
      SignInFlowPlan(
        kind = SignInFlowKind.AUTHENTICATION,
        username = "profile",
        site = SessionGallerySite.EX_HENTAI,
      ),
      SignInFlowWire.plan("authentication"),
    )
  }

  @Test
  fun helpersReadTheirFields() {
    assertEquals(
      SignInCommit("profile", SessionGallerySite.EX_HENTAI),
      decideSignInCommit("identity", "profile", true, call),
    )
    assertEquals(
      SignInCommit("identity", SessionGallerySite.PUBLIC),
      decideSignInCommit("identity", null, false, call),
    )
    assertEquals(
      SignInCommit("profile", SessionGallerySite.PUBLIC),
      decideSignInCommit(null, "profile", false, call),
    )
    assertEquals(
      SignInCommit(null, SessionGallerySite.PUBLIC),
      decideSignInCommit(null, null, false, call),
    )
    assertEquals(
      WebViewSignInPage(false, false),
      decideWebViewSignInPage(false, false, true, true, call),
    )
    assertEquals(
      WebViewSignInPage(true, false),
      decideWebViewSignInPage(true, false, true, false, call),
    )
    assertEquals(
      WebViewSignInPage(false, true),
      decideWebViewSignInPage(true, false, false, true, call),
    )
    assertEquals(
      WebViewSignInPage(false, false),
      decideWebViewSignInPage(true, true, true, true, call),
    )
    assertTrue(avatarFailureRefreshesProfile(404, call))
    assertFalse(avatarFailureRefreshesProfile(500, call))
    assertFalse(avatarFailureRefreshesProfile(null, call))
  }

  private fun respond(envelope: ApiEnvelope<SignInFlowPlan>): (ByteBuffer, Int) -> ByteArray =
    { _, _ ->
      rustCbor.encodeToByteArray(envelope)
    }

  private fun ok(plan: SignInFlowPlan) =
    respond(ApiEnvelope(version = 1, module = "signInFlow", payload = plan))

  @Test
  fun validatesTheEnvelope() {
    val request = SignInFlowWire.requests.getValue("avatarMissing")
    val plan = SignInFlowPlan(kind = SignInFlowKind.AVATAR_FAILURE, refreshProfile = true)
    var seen: SignInFlowRequest? = null
    assertEquals(
      plan,
      planSignInFlow(request) { buffer, size ->
        val bytes = ByteArray(size)
        buffer.get(bytes)
        seen = rustCbor.decodeFromByteArray<SignInFlowRequest>(bytes)
        rustCbor.encodeToByteArray(ApiEnvelope(version = 1, module = "signInFlow", payload = plan))
      },
    )
    assertEquals(request, seen)
    for (bad in
      listOf(
        ApiEnvelope(version = 1, module = "other", payload = plan),
        ApiEnvelope(version = 2, module = "signInFlow", payload = plan),
        ApiEnvelope(
          version = 1,
          module = "signInFlow",
          payload = plan.copy(kind = SignInFlowKind.FOLLOW_UP),
        ),
      )) {
      assertFailsWith<IllegalArgumentException> { planSignInFlow(request, respond(bad)) }
    }
    val failure =
      assertFailsWith<RustFailureException> {
        planSignInFlow(
          request,
          respond(
            ApiEnvelope(
              version = 1,
              module = "signInFlow",
              error = RustError(RustErrorKind.ERROR, "x"),
            )
          ),
        )
      }
    assertEquals(RustError(RustErrorKind.ERROR, "x"), failure.failure)
  }

  @Test
  fun helpersRefusePlansTheyCannotAct() {
    val followUp = SignInFlowKind.FOLLOW_UP
    val probe =
      SignInFollowUpStep(
        SignInFollowUpRequest.USER_CONFIG,
        SessionGallerySite.EX_HENTAI,
        true,
        true,
      )
    val news = SignInFollowUpStep(SignInFollowUpRequest.NEWS, null, false, false)
    assertEquals(
      listOf(news, probe),
      planSignInFollowUp(ok(SignInFlowPlan(followUp, steps = listOf(news, probe)))),
    )
    for (steps in
      listOf(
        emptyList(),
        listOf(news),
        listOf(probe, probe),
        listOf(probe.copy(site = null)),
        listOf(probe, news.copy(site = SessionGallerySite.PUBLIC)),
      )) {
      assertFailsWith<IllegalArgumentException> {
        planSignInFollowUp(ok(SignInFlowPlan(followUp, steps = steps)))
      }
    }
    assertFailsWith<IllegalArgumentException> {
      decideSignInCommit(
        "a",
        null,
        false,
        ok(SignInFlowPlan(SignInFlowKind.AUTHENTICATION, username = "a")),
      )
    }
  }
}
