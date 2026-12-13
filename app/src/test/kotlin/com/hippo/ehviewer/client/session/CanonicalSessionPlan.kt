package com.hippo.ehviewer.client.session

import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.auth.SessionGallerySite
import com.hippo.ehviewer.bridge.auth.SessionLifecycleCommand
import com.hippo.ehviewer.bridge.auth.SessionLifecycleCommandKind
import com.hippo.ehviewer.bridge.auth.SessionLifecycleMode
import com.hippo.ehviewer.bridge.auth.SessionLifecyclePlan
import com.hippo.ehviewer.bridge.auth.SessionLifecycleSnapshot
import com.hippo.ehviewer.bridge.auth.SessionLifecycleState
import com.hippo.ehviewer.bridge.auth.SessionProfileUpdate

/**
 * The lifecycle planner the controller tests run without the native library: the Kotlin plan the
 * bridge checked Rust against before C4 slice 7. `SessionPolicyParityTest` holds it to Rust's
 * answer for every request in `session_lifecycle_wire.tsv`.
 */
internal fun canonicalPlan(
  snapshot: SessionLifecycleSnapshot,
  command: SessionLifecycleCommand,
): SessionLifecyclePlan =
  when (command.kind) {
    SessionLifecycleCommandKind.RESTORE ->
      when {
        snapshot.signInRequired ->
          nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, snapshot.hasAuthCookies)
        snapshot.storedSignedIn && snapshot.hasAuthCookies ->
          SessionLifecyclePlan(
            state = SessionLifecycleState(SessionLifecycleMode.AUTHENTICATED, snapshot.username),
            site = snapshot.site,
            clearCookies = false,
            profileUpdate = SessionProfileUpdate.keep(),
          )
        snapshot.storedSignedIn ->
          nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, clearCookies = false)
        else -> nonAuthenticated(SessionLifecycleMode.GUEST, snapshot.hasAuthCookies)
      }
    SessionLifecycleCommandKind.SIGN_IN_SUCCEEDED -> {
      if (!snapshot.hasAuthCookies) {
        throw RustFailureException(RustError(RustErrorKind.NEED_LOGIN))
      }
      val username = command.username
      SessionLifecyclePlan(
        state =
          SessionLifecycleState(
            SessionLifecycleMode.AUTHENTICATED,
            username ?: snapshot.username,
          ),
        site = requireNotNull(command.site),
        clearCookies = false,
        profileUpdate = username?.let(SessionProfileUpdate::set) ?: SessionProfileUpdate.keep(),
      )
    }
    SessionLifecycleCommandKind.ENTER_GUEST ->
      nonAuthenticated(SessionLifecycleMode.GUEST, clearCookies = true)
    SessionLifecycleCommandKind.SIGN_OUT ->
      nonAuthenticated(SessionLifecycleMode.SIGN_IN_REQUIRED, clearCookies = true)
  }

private fun nonAuthenticated(mode: SessionLifecycleMode, clearCookies: Boolean) =
  SessionLifecyclePlan(
    state = SessionLifecycleState(mode),
    site = SessionGallerySite.PUBLIC,
    clearCookies = clearCookies,
    profileUpdate = SessionProfileUpdate.clear(),
  )
