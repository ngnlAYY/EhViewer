package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.WireTable

/**
 * `crates/domain/test_data/sign_in_flow_wire.tsv`, checked by the `eh_domain::session::sign_in`
 * tests, with the request Android sends for each case.
 */
internal object SignInFlowWire {
  val table = WireTable("sign_in_flow_wire", crate = "domain")

  private fun authentication(username: String?, profileName: String?, probeSucceeded: Boolean) =
    SignInFlowRequest(
      kind = SignInFlowKind.AUTHENTICATION,
      username = username,
      profileName = profileName,
      probeSucceeded = probeSucceeded,
    )

  private fun page(
    finished: Boolean,
    completionInFlight: Boolean,
    cloudflareBypassed: Boolean,
    signedIn: Boolean,
  ) =
    SignInFlowRequest(
      kind = SignInFlowKind.WEB_VIEW_PAGE,
      finished = finished,
      completionInFlight = completionInFlight,
      cloudflareBypassed = cloudflareBypassed,
      signedIn = signedIn,
    )

  private fun avatar(httpStatus: Int?) =
    SignInFlowRequest(kind = SignInFlowKind.AVATAR_FAILURE, httpStatus = httpStatus)

  val requests: Map<String, SignInFlowRequest> =
    linkedMapOf(
      "followUp" to SignInFlowRequest(kind = SignInFlowKind.FOLLOW_UP),
      "authentication" to authentication("identity", "profile", true),
      "authenticationPassword" to authentication("identity", null, false),
      "authenticationWebView" to authentication(null, "profile", false),
      "authenticationNone" to authentication(null, null, false),
      "pageLoading" to page(false, false, true, true),
      "pageFinished" to page(true, false, false, false),
      "pageBypassed" to page(true, false, true, false),
      "pageSignedIn" to page(true, false, false, true),
      "pageBoth" to page(true, false, true, true),
      "pageInFlight" to page(true, true, true, true),
      "avatarMissing" to avatar(404),
      "avatarServer" to avatar(500),
      "avatarOther" to avatar(null),
    )

  /**
   * The page states in the table: finished, completion in flight, Cloudflare bypassed, signed in.
   */
  val pages =
    listOf(
      listOf(false, false, true, true),
      listOf(true, false, false, false),
      listOf(true, false, true, false),
      listOf(true, false, false, true),
      listOf(true, false, true, true),
      listOf(true, true, true, true),
    )

  fun plan(name: String): SignInFlowPlan =
    planSignInFlow(requests.getValue(name), table::nativeCall)
}
