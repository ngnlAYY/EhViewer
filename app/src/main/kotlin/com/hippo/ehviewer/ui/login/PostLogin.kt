package com.hippo.ehviewer.ui.login

import com.ehviewer.core.util.logcat
import com.hippo.ehviewer.bridge.auth.SessionGallerySite
import com.hippo.ehviewer.bridge.auth.SignInCommit
import com.hippo.ehviewer.bridge.auth.SignInFollowUpRequest
import com.hippo.ehviewer.bridge.auth.SignInFollowUpStep
import com.hippo.ehviewer.bridge.auth.decideSignInCommit
import com.hippo.ehviewer.bridge.auth.planSignInFollowUp
import com.hippo.ehviewer.client.EhCookieStore
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.client.session.SessionAttempt
import com.hippo.ehviewer.client.session.SessionAuthentication
import com.hippo.ehviewer.client.session.SessionProfile
import com.hippo.ehviewer.client.session.sessionController
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope

/** Refreshes account presentation without allowing a stale response to outlive logout. */
suspend fun refreshAccountInfo() {
  try {
    sessionController.refreshProfile {
      EhEngine.getProfile().let { SessionProfile(it.displayName, it.avatar) }
    }
  } catch (error: CancellationException) {
    throw error
  } catch (error: Exception) {
    logcat("PostLogin") { "Account profile refresh failed: ${error::class.simpleName}" }
  }
}

/**
 * Completes one password or WebView authentication through the serialized session controller.
 *
 * Rust plans the follow-up requests and decides what they mean; Android runs them under the caller.
 * The returned value is `false` when a newer session transition superseded [attempt].
 */
internal suspend fun postLogin(attempt: SessionAttempt, username: String? = null): Boolean =
  sessionController.finishSignIn(attempt) {
    followUpSignIn(username, planSignInFollowUp(), ::decideSignInCommit, ::runFollowUp)
  }

private suspend fun runFollowUp(step: SignInFollowUpStep): SessionProfile? {
  val profile =
    when (step.request) {
      SignInFollowUpRequest.PROFILE ->
        EhEngine.getProfile().let { SessionProfile(it.displayName, it.avatar) }
      SignInFollowUpRequest.NEWS -> {
        EhEngine.getNews(false)
        null
      }
      SignInFollowUpRequest.USER_CONFIG -> {
        EhEngine.getUConfig(
          if (step.site == SessionGallerySite.EX_HENTAI) EhUrl.SITE_EX else EhUrl.SITE_E
        )
        null
      }
    }
  if (step.flushCookies) EhCookieStore.flush()
  return profile
}

/**
 * Runs every follow-up step at once, then commits what [decide] makes of their results. A failed
 * step does not fail the sign-in; it is logged unless it is the probe, whose failure is an answer.
 *
 * @param run Runs one step and returns the profile a profile step read.
 */
internal suspend fun followUpSignIn(
  username: String?,
  steps: List<SignInFollowUpStep>,
  decide: (username: String?, profileName: String?, probeSucceeded: Boolean) -> SignInCommit,
  run: suspend (SignInFollowUpStep) -> SessionProfile?,
): SessionAuthentication = coroutineScope {
  val results = steps.map { step -> async { step to attempt(step, run) } }.awaitAll()
  val profile = results.firstNotNullOfOrNull { (_, result) -> result.getOrNull() }
  val probeSucceeded = results.single { (step, _) -> step.probe }.second.isSuccess
  val commit = decide(username, profile?.displayName, probeSucceeded)
  SessionAuthentication(commit.username, profile, commit.site)
}

private suspend fun attempt(
  step: SignInFollowUpStep,
  run: suspend (SignInFollowUpStep) -> SessionProfile?,
): Result<SessionProfile?> =
  try {
    Result.success(run(step))
  } catch (error: CancellationException) {
    throw error
  } catch (error: Exception) {
    if (!step.probe) {
      logcat("PostLogin") { "Session follow-up failed: ${error::class.simpleName}" }
    }
    Result.failure(error)
  }
