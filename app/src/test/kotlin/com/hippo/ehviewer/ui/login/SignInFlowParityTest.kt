package com.hippo.ehviewer.ui.login

import coil3.network.HttpException
import coil3.network.NetworkResponse
import com.hippo.ehviewer.bridge.auth.SessionGallerySite
import com.hippo.ehviewer.bridge.auth.SignInFlowWire
import com.hippo.ehviewer.bridge.auth.SignInFollowUpRequest
import com.hippo.ehviewer.bridge.auth.SignInFollowUpStep
import com.hippo.ehviewer.bridge.auth.avatarFailureRefreshesProfile
import com.hippo.ehviewer.bridge.auth.decideSignInCommit
import com.hippo.ehviewer.bridge.auth.decideWebViewSignInPage
import com.hippo.ehviewer.bridge.auth.planSignInFollowUp
import com.hippo.ehviewer.client.session.SessionAuthentication
import com.hippo.ehviewer.client.session.SessionProfile
import java.io.IOException
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking

/**
 * The sign-in decisions Kotlin made before C4 slice 6 (copied from `446803a43`), against the Rust
 * ones on the same facts. The wire table answers every request.
 */
class SignInFlowParityTest {
  private val call = SignInFlowWire.table::nativeCall

  /** One run of the old follow-up: which requests ran, and what was flushed after which. */
  private val legacyFollowUp =
    listOf(
      "profile" to false,
      "news" to false,
      "uconfig e-hentai" to true,
      "uconfig exhentai (site probe)" to true,
    )

  private fun SignInFollowUpStep.legacyName() =
    when (request) {
      SignInFollowUpRequest.PROFILE -> "profile"
      SignInFollowUpRequest.NEWS -> "news"
      SignInFollowUpRequest.USER_CONFIG ->
        if (site == SessionGallerySite.EX_HENTAI) "uconfig exhentai (site probe)"
        else "uconfig e-hentai"
    }

  @Test
  fun theFollowUpRunsTheSameRequests() {
    val steps = planSignInFollowUp(call)
    assertEquals(legacyFollowUp, steps.map { it.legacyName() to it.flushCookies })
    assertEquals(listOf(false, false, false, true), steps.map { it.probe })
  }

  private fun decide(username: String?, profileName: String?, probeSucceeded: Boolean) =
    decideSignInCommit(username, profileName, probeSucceeded, call)

  @Test
  fun followUpCommitsWhatTheOldFlowCommitted() = runBlocking {
    val steps = planSignInFollowUp(call)
    val ran = CopyOnWriteArrayList<SignInFollowUpRequest>()
    val allStarted = CompletableDeferred<Unit>()
    val everything =
      followUpSignIn("identity", steps, ::decide) { step ->
        ran += step.request
        if (ran.size == steps.size) allStarted.complete(Unit)
        // Every step waits for the others: they run at once.
        allStarted.await()
        if (step.request == SignInFollowUpRequest.PROFILE) SessionProfile("profile", "avatar")
        else null
      }
    val legacyName = SessionProfile("profile", "avatar").displayName
    assertEquals(
      SessionAuthentication(
        legacyName,
        SessionProfile("profile", "avatar"),
        SessionGallerySite.EX_HENTAI,
      ),
      everything,
    )
    assertEquals(steps.size, ran.size)

    val failing =
      followUpSignIn("identity", steps, ::decide) { step ->
        when {
          step.request == SignInFollowUpRequest.NEWS -> null
          step.probe || step.request == SignInFollowUpRequest.PROFILE -> throw IOException("down")
          else -> null
        }
      }
    assertEquals(SessionAuthentication("identity", null, SessionGallerySite.PUBLIC), failing)

    assertFailsWith<CancellationException> {
      followUpSignIn("identity", steps, ::decide) { throw CancellationException("stop") }
    }
    Unit
  }

  @Test
  fun webViewPagesActAsBefore() {
    for ((finished, inFlight, bypassed, signedIn) in SignInFlowWire.pages) {
      var legacyDisable = false
      var legacyComplete = false
      if (finished && !inFlight) {
        if (bypassed) legacyDisable = true
        if (signedIn) legacyComplete = true
      }
      val page = decideWebViewSignInPage(finished, inFlight, bypassed, signedIn, call)
      assertEquals(legacyDisable to legacyComplete, page.disableDesktopSite to page.complete)
    }
  }

  @Test
  fun onlyAMissingAvatarRefreshesTheProfile() {
    for (error in
      listOf<Throwable>(
        HttpException(NetworkResponse(code = 404)),
        HttpException(NetworkResponse(code = 500)),
        IOException("offline"),
      )) {
      val legacy = error is HttpException && error.response.code == 404
      assertEquals(
        legacy,
        avatarFailureRefreshesProfile((error as? HttpException)?.response?.code, call),
      )
    }
  }
}
