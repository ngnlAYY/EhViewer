package com.hippo.ehviewer.ui.login

import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenAction
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenEffect
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenWire
import com.hippo.ehviewer.client.session.SessionAttempt
import java.io.IOException
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch

/**
 * The interactions the screenshots cannot show: the pages, the cookie store's facts and how the
 * completion ends. Every Rust answer comes from `web_view_sign_in_screen_wire.tsv`; the screen's
 * job runs unconfined, so each page is handled before the next line unless a fake suspends it.
 */
class WebViewSignInControllerTest {
  private val scope = CoroutineScope(SupervisorJob())
  private val log = mutableListOf<String>()
  private val pages = Channel<Boolean>(Channel.UNLIMITED)
  private var cookies = PageCookies(cloudflareBypassed = false, signedIn = false)
  private val completion = CompletableDeferred<Boolean>()
  private val model = WebViewSignInScreenModel.start(WebViewSignInScreenWire::nativeCall)

  private val session =
    object : WebViewSignInSession {
      override suspend fun begin(): SessionAttempt {
        log += "begin"
        return SessionAttempt(ATTEMPT)
      }

      override suspend fun complete(attempt: SessionAttempt): Boolean {
        log += "complete ${attempt.generation}"
        return completion.await()
      }
    }

  private fun launch(): Job {
    val controller =
      WebViewSignInController(
        model = model,
        session = session,
        pages = pages.receiveAsFlow(),
        cookies = { cookies },
        flushCookies = { log += "flush" },
        disableDesktopSite = { log += "desktop off" },
        destroyWebView = { log += "destroy" },
        popBack = { log += "pop" },
        logFailure = { log += "failed ${it::class.simpleName}" },
      )
    return scope.launch(Dispatchers.Unconfined) { controller.launched() }
  }

  private fun page(finished: Boolean, cloudflareBypassed: Boolean, signedIn: Boolean) {
    cookies = PageCookies(cloudflareBypassed, signedIn)
    pages.trySend(finished)
  }

  @AfterTest fun stop() = scope.cancel()

  @Test
  fun aCommittedSignInDestroysTheWebViewAndLaterPagesDoNothing() {
    assertFalse(model.view.showWebView)
    launch()
    assertTrue(model.view.showWebView)
    page(finished = false, cloudflareBypassed = true, signedIn = true)
    page(finished = true, cloudflareBypassed = true, signedIn = false)
    page(finished = false, cloudflareBypassed = true, signedIn = false)
    page(finished = true, cloudflareBypassed = false, signedIn = true)
    completion.complete(true)
    page(finished = true, cloudflareBypassed = true, signedIn = true)
    assertEquals(listOf("begin", "desktop off", "flush", "complete $ATTEMPT", "destroy"), log)
  }

  @Test
  fun aSupersededSignInLeavesTheScreen() {
    launch()
    page(finished = true, cloudflareBypassed = true, signedIn = true)
    completion.complete(false)
    assertEquals(
      listOf("begin", "desktop off", "flush", "complete $ATTEMPT", "destroy", "pop"),
      log,
    )
  }

  @Test
  fun aFailedSignInIsLoggedBeforeTheScreenLeaves() {
    launch()
    page(finished = true, cloudflareBypassed = false, signedIn = true)
    completion.completeExceptionally(IOException("offline"))
    assertEquals(
      listOf("begin", "flush", "complete $ATTEMPT", "failed IOException", "destroy", "pop"),
      log,
    )
  }

  @Test
  fun aScreenThatLeavesDuringTheCompletionRunsNothingMore() {
    val job = launch()
    page(finished = true, cloudflareBypassed = false, signedIn = true)
    job.cancel()
    assertEquals(listOf("begin", "flush", "complete $ATTEMPT"), log)
    assertTrue(job.isCancelled)
  }

  /** The page decision Kotlin made before C4 slice 6 (copied from `446803a43`), against Rust's. */
  @Test
  fun pagesActAsTheyDidBefore() {
    for ((finished, inFlight, bypassed, signedIn) in LEGACY_PAGES) {
      var legacyDisable = false
      var legacyComplete = false
      if (finished && !inFlight) {
        if (bypassed) legacyDisable = true
        if (signedIn) legacyComplete = true
      }
      val screen = WebViewSignInScreenModel.start(WebViewSignInScreenWire::nativeCall)
      screen.send(WebViewSignInScreenAction.LAUNCHED)
      screen.send(WebViewSignInScreenAction.ATTEMPT_BEGUN)
      if (inFlight) {
        screen.send(WebViewSignInScreenAction.PAGE_CHANGED, true, PageCookies(false, true))
      }
      val effects =
        screen.send(
          WebViewSignInScreenAction.PAGE_CHANGED,
          finished,
          PageCookies(bypassed, signedIn),
        )
      assertEquals(
        legacyDisable to legacyComplete,
        (WebViewSignInScreenEffect.DISABLE_DESKTOP_SITE in effects) to
          (WebViewSignInScreenEffect.COMPLETE_SIGN_IN in effects),
      )
    }
  }

  private companion object {
    const val ATTEMPT = 7L

    /** Finished, completion in flight, Cloudflare bypassed, signed in. */
    val LEGACY_PAGES =
      listOf(
        listOf(false, false, true, true),
        listOf(true, false, false, false),
        listOf(true, false, true, false),
        listOf(true, false, false, true),
        listOf(true, false, true, true),
        listOf(true, true, true, true),
      )
  }
}
