@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** V1 operations owned by `eh_domain::session::sign_in`. */
@Serializable
internal enum class SignInFlowKind {
  @SerialName("followUp") FOLLOW_UP,
  @SerialName("authentication") AUTHENTICATION,
  @SerialName("webViewPage") WEB_VIEW_PAGE,
  @SerialName("avatarFailure") AVATAR_FAILURE,
}

/** A request that follows a sign-in. */
@Serializable
internal enum class SignInFollowUpRequest {
  @SerialName("profile") PROFILE,
  @SerialName("news") NEWS,
  @SerialName("userConfig") USER_CONFIG,
}

/**
 * One request that follows a sign-in; every step runs at once.
 *
 * @property site The site of a [SignInFollowUpRequest.USER_CONFIG] request.
 * @property flushCookies Flush the cookie store once the request succeeds.
 * @property probe This step's success decides the site; its failure is an answer and is not logged.
 */
@Serializable
internal data class SignInFollowUpStep(
  val request: SignInFollowUpRequest,
  val site: SessionGallerySite? = null,
  val flushCookies: Boolean,
  val probe: Boolean,
)

/** V1 request: the facts one decision needs. Credentials and cookie values never cross. */
@Serializable
internal data class SignInFlowRequest(
  @EncodeDefault val version: Int = 1,
  val kind: SignInFlowKind,
  val username: String? = null,
  val profileName: String? = null,
  val probeSucceeded: Boolean = false,
  val finished: Boolean = false,
  val completionInFlight: Boolean = false,
  val cloudflareBypassed: Boolean = false,
  val signedIn: Boolean = false,
  val httpStatus: Int? = null,
)

/** V1 result; each kind fills its own fields. */
@Serializable
internal data class SignInFlowPlan(
  val kind: SignInFlowKind,
  val steps: List<SignInFollowUpStep> = emptyList(),
  val username: String? = null,
  val site: SessionGallerySite? = null,
  val disableDesktopSite: Boolean = false,
  val complete: Boolean = false,
  val refreshProfile: Boolean = false,
)

/** Makes one sign-in flow decision and validates its envelope. */
internal fun planSignInFlow(
  request: SignInFlowRequest,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeSignInFlowV1,
): SignInFlowPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<SignInFlowPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "SignInFlow",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "signInFlow") {
    "Unexpected sign-in flow contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing sign-in flow payload" }
  require(plan.kind == request.kind) { "Invalid sign-in flow result" }
  return plan
}

/** The requests to run once a sign-in has the identity cookies; exactly one is the probe. */
internal fun planSignInFollowUp(
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeSignInFlowV1
): List<SignInFollowUpStep> {
  val steps = planSignInFlow(SignInFlowRequest(kind = SignInFlowKind.FOLLOW_UP), nativeCall).steps
  require(
    steps.count { it.probe } == 1 &&
      steps.all { (it.request == SignInFollowUpRequest.USER_CONFIG) == (it.site != null) }
  ) {
    "Invalid sign-in follow-up"
  }
  return steps
}

/** The account name and gallery site a sign-in commits. */
internal data class SignInCommit(val username: String?, val site: SessionGallerySite)

/**
 * What a sign-in commits, from the name the password response gave, the profile's display name and
 * whether the probe succeeded.
 */
internal fun decideSignInCommit(
  username: String?,
  profileName: String?,
  probeSucceeded: Boolean,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeSignInFlowV1,
): SignInCommit {
  val plan =
    planSignInFlow(
      SignInFlowRequest(
        kind = SignInFlowKind.AUTHENTICATION,
        username = username,
        profileName = profileName,
        probeSucceeded = probeSucceeded,
      ),
      nativeCall,
    )
  return SignInCommit(plan.username, requireNotNull(plan.site) { "Missing sign-in site" })
}

/** What a `WebView` sign-in page that changed its loading state means. */
internal data class WebViewSignInPage(val disableDesktopSite: Boolean, val complete: Boolean)

/** Decides from the page state and what the cookie store holds. */
internal fun decideWebViewSignInPage(
  finished: Boolean,
  completionInFlight: Boolean,
  cloudflareBypassed: Boolean,
  signedIn: Boolean,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeSignInFlowV1,
): WebViewSignInPage {
  val plan =
    planSignInFlow(
      SignInFlowRequest(
        kind = SignInFlowKind.WEB_VIEW_PAGE,
        finished = finished,
        completionInFlight = completionInFlight,
        cloudflareBypassed = cloudflareBypassed,
        signedIn = signedIn,
      ),
      nativeCall,
    )
  return WebViewSignInPage(plan.disableDesktopSite, plan.complete)
}

/**
 * Whether an avatar that failed with [httpStatus] (null: not an HTTP failure) refreshes the
 * profile.
 */
internal fun avatarFailureRefreshesProfile(
  httpStatus: Int?,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeSignInFlowV1,
): Boolean =
  planSignInFlow(
      SignInFlowRequest(kind = SignInFlowKind.AVATAR_FAILURE, httpStatus = httpStatus),
      nativeCall,
    )
    .refreshProfile

/** V1 `eh_domain::session::sign_in` operation. */
private external fun nativeSignInFlowV1(request: ByteBuffer, size: Int): ByteArray
