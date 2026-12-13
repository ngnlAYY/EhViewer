package com.hippo.ehviewer.client.session

import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.auth.SessionFailureDecision
import com.hippo.ehviewer.bridge.auth.SessionFailureDecisionKind
import com.hippo.ehviewer.bridge.auth.SessionFailureSnapshot
import com.hippo.ehviewer.bridge.auth.SessionFailureSourceKind
import com.hippo.ehviewer.bridge.auth.SessionGallerySite
import com.hippo.ehviewer.bridge.auth.SessionLifecycleWire
import com.hippo.ehviewer.bridge.auth.SessionPolicyWire
import com.hippo.ehviewer.client.EhUrl
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The session decisions Kotlin re-derived to check Rust before C4 slice 7 (copied from
 * `ac86414c1`), against Rust's answers in the wire tables.
 */
class SessionPolicyParityTest {
  /** The snapshot `EhEngine` built before it passed the raw facts. */
  private class LegacySnapshot(
    val site: SessionGallerySite,
    val cloudflareChallenge: Boolean,
    val emptyBody: Boolean,
    val domainError: RustError?,
    val httpStatusSuccess: Boolean,
    val parse: Boolean,
    val nonHtmlText: Boolean?,
  )

  private fun SessionFailureSnapshot.legacy(): LegacySnapshot {
    val cloudflareChallenge = cfMitigated == "challenge"
    return LegacySnapshot(
      site =
        if (host == EhUrl.DOMAIN_EX) SessionGallerySite.EX_HENTAI else SessionGallerySite.PUBLIC,
      cloudflareChallenge = cloudflareChallenge,
      emptyBody = emptyBody,
      domainError = if (cloudflareChallenge || emptyBody) null else domainError,
      httpStatusSuccess = httpStatus in 200..299,
      parse = source.kind == SessionFailureSourceKind.PARSE,
      nonHtmlText = source.nonHtmlText,
    )
  }

  private fun expectedDecision(snapshot: LegacySnapshot): SessionFailureDecision =
    when {
      snapshot.cloudflareChallenge ->
        SessionFailureDecision(SessionFailureDecisionKind.CLOUDFLARE_CHALLENGE)
      snapshot.emptyBody ->
        SessionFailureDecision(
          kind = SessionFailureDecisionKind.EMPTY_BODY_IP_BANNED,
          site = snapshot.site,
        )
      snapshot.domainError?.kind == RustErrorKind.GALLERY_UNAVAILABLE ->
        SessionFailureDecision(
          kind = SessionFailureDecisionKind.DOMAIN,
          error = snapshot.domainError,
        )
      !snapshot.httpStatusSuccess -> SessionFailureDecision(SessionFailureDecisionKind.HTTP_STATUS)
      snapshot.domainError != null ->
        SessionFailureDecision(
          kind = SessionFailureDecisionKind.DOMAIN,
          error = snapshot.domainError,
        )
      snapshot.parse && snapshot.nonHtmlText == true ->
        SessionFailureDecision(SessionFailureDecisionKind.NON_HTML_TEXT_IP_BANNED)
      snapshot.parse -> SessionFailureDecision(SessionFailureDecisionKind.PARSE_FAILURE)
      else -> SessionFailureDecision(SessionFailureDecisionKind.RETHROW)
    }

  @Test
  fun failedResponsesClassifyAsBefore() {
    SessionPolicyWire.snapshots.forEach { (name, snapshot) ->
      assertEquals(expectedDecision(snapshot.legacy()), SessionPolicyWire.classify(name), name)
    }
  }

  @Test
  fun lifecycleTransitionsPlanAsBefore() {
    SessionLifecycleWire.requests.forEach { (name, request) ->
      val (snapshot, command) = request
      val legacy = runCatching { canonicalPlan(snapshot, command) }
      val rust = runCatching { SessionLifecycleWire.plan(name) }
      assertEquals(legacy.getOrNull(), rust.getOrNull(), name)
      assertEquals(
        (legacy.exceptionOrNull() as? RustFailureException)?.failure,
        (rust.exceptionOrNull() as? RustFailureException)?.failure,
        name,
      )
    }
  }
}
