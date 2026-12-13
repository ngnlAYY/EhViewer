package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.WireTable

/**
 * `crates/domain/test_data/session_policy_wire.tsv`, checked by the `eh_domain::session` tests,
 * with the snapshot `EhEngine` sends for each case.
 */
internal object SessionPolicyWire {
  val table = WireTable("session_policy_wire", crate = "domain")

  private fun case(
    host: String = "e-hentai.org",
    cfMitigated: String? = null,
    emptyBody: Boolean = false,
    domainError: RustError? = null,
    httpStatus: Int = 200,
    source: SessionFailureSource = SessionFailureSource.other(),
  ) = SessionFailureSnapshot(host, cfMitigated, emptyBody, domainError, httpStatus, source)

  val snapshots: Map<String, SessionFailureSnapshot> =
    linkedMapOf(
      "challenge" to case(cfMitigated = "challenge", emptyBody = true, httpStatus = 403),
      "managed" to case(cfMitigated = "managed"),
      "emptyPublic" to case(emptyBody = true),
      "emptyForums" to case(host = "forums.e-hentai.org", emptyBody = true),
      "emptyEx" to case(host = "exhentai.org", emptyBody = true),
      "unavailable" to
        case(
          domainError = RustError(RustErrorKind.GALLERY_UNAVAILABLE, "removed"),
          httpStatus = 404,
        ),
      "statusBeforeDomain" to
        case(domainError = RustError(RustErrorKind.NEED_LOGIN), httpStatus = 503),
      "redirect" to case(httpStatus = 302),
      "domain" to case(domainError = RustError(RustErrorKind.NO_HITS)),
      "nonHtml" to case(source = SessionFailureSource.parse(nonHtmlText = true)),
      "parse" to case(httpStatus = 299, source = SessionFailureSource.parse(nonHtmlText = false)),
      "rethrow" to case(),
    )

  fun classify(name: String): SessionFailureDecision =
    classifySessionFailure(snapshots.getValue(name), table::bufferCall).decision
}

/**
 * `crates/domain/test_data/session_lifecycle_wire.tsv`, checked by the
 * `eh_domain::session::lifecycle` tests, with the request `SessionController` sends for each case.
 */
internal object SessionLifecycleWire {
  val table = WireTable("session_lifecycle_wire", crate = "domain")

  private fun snapshot(hasAuthCookies: Boolean, storedSignedIn: Boolean, signInRequired: Boolean) =
    SessionLifecycleSnapshot(
      hasAuthCookies = hasAuthCookies,
      storedSignedIn = storedSignedIn,
      signInRequired = signInRequired,
      username = "reader",
      site = SessionGallerySite.EX_HENTAI,
    )

  private val anonymous =
    SessionLifecycleSnapshot(
      hasAuthCookies = false,
      storedSignedIn = false,
      signInRequired = false,
      site = SessionGallerySite.PUBLIC,
    )

  val requests: Map<String, Pair<SessionLifecycleSnapshot, SessionLifecycleCommand>> =
    linkedMapOf<String, Pair<SessionLifecycleSnapshot, SessionLifecycleCommand>>().apply {
      for (cookies in listOf(false, true)) {
        for (stored in listOf(false, true)) {
          for (required in listOf(false, true)) {
            val name =
              "restore" +
                listOf(cookies, stored, required).joinToString("") {
                  if (it) "1" else "0"
                }
            put(name, snapshot(cookies, stored, required) to SessionLifecycleCommand.restore())
          }
        }
      }
      put("restoreAnonymous", anonymous to SessionLifecycleCommand.restore())
      put(
        "signIn",
        snapshot(true, false, true) to
          SessionLifecycleCommand.signInSucceeded("canonical", SessionGallerySite.EX_HENTAI),
      )
      put(
        "signInUnknown",
        snapshot(true, false, true) to
          SessionLifecycleCommand.signInSucceeded(null, SessionGallerySite.PUBLIC),
      )
      put(
        "signInWithoutCookies",
        snapshot(false, false, true) to
          SessionLifecycleCommand.signInSucceeded("reader", SessionGallerySite.PUBLIC),
      )
      put("enterGuest", snapshot(true, true, false) to SessionLifecycleCommand.enterGuest())
      put("signOut", snapshot(true, true, false) to SessionLifecycleCommand.signOut())
      put("signOutAnonymous", anonymous to SessionLifecycleCommand.signOut())
    }

  fun plan(name: String): SessionLifecyclePlan {
    val (snapshot, command) = requests.getValue(name)
    return planSessionLifecycle(snapshot, command, table::bufferCall)
  }
}
