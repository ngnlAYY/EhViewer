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

  private fun avatar(httpStatus: Int?) =
    SignInFlowRequest(kind = SignInFlowKind.AVATAR_FAILURE, httpStatus = httpStatus)

  val requests: Map<String, SignInFlowRequest> =
    linkedMapOf(
      "followUp" to SignInFlowRequest(kind = SignInFlowKind.FOLLOW_UP),
      "authentication" to authentication("identity", "profile", true),
      "authenticationPassword" to authentication("identity", null, false),
      "authenticationWebView" to authentication(null, "profile", false),
      "authenticationNone" to authentication(null, null, false),
      "avatarMissing" to avatar(404),
      "avatarServer" to avatar(500),
      "avatarOther" to avatar(null),
    )

  fun plan(name: String): SignInFlowPlan =
    planSignInFlow(requests.getValue(name), table::nativeCall)
}
