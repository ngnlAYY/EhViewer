package com.hippo.ehviewer.ui.login

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.SignInOutcome
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenAction
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenCall
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenEffect
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenPlan
import com.hippo.ehviewer.bridge.screen.WebViewSignInScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeWebViewSignInScreen
import com.hippo.ehviewer.bridge.screen.planWebViewSignInScreen
import com.hippo.ehviewer.client.session.SessionAttempt
import com.hippo.ehviewer.client.session.sessionController
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.withContext

/** The library call the screen's state goes through; tests provide a wire table. */
internal val LocalWebViewSignInScreenCall =
  staticCompositionLocalOf<WebViewSignInScreenCall> { nativeWebViewSignInScreen }

/** The session steps the screen runs; tests provide fakes. */
internal interface WebViewSignInSession {
  /** Clears the previous identity and returns the new attempt's token. */
  suspend fun begin(): SessionAttempt

  /** Completes [attempt]; `false` when a newer session transition superseded it. */
  suspend fun complete(attempt: SessionAttempt): Boolean
}

/** The app's session: the session controller and the sign-in follow-up. */
internal object AppWebViewSignInSession : WebViewSignInSession {
  override suspend fun begin() = sessionController.beginSignIn()

  override suspend fun complete(attempt: SessionAttempt) = postLogin(attempt)
}

/** The session the screen runs; tests provide fakes. */
internal val LocalWebViewSignInSession =
  staticCompositionLocalOf<WebViewSignInSession> { AppWebViewSignInSession }

/** What the cookie store holds when a page changes its loading state. */
internal data class PageCookies(val cloudflareBypassed: Boolean, val signedIn: Boolean)

/**
 * The screen's state, owned by Rust (`eh_domain::screen::web_view_sign_in`): the opaque bytes it
 * returned last and the view they render. Like the original's values, it lives in `remember`.
 */
@Stable
internal class WebViewSignInScreenModel
private constructor(
  private val call: WebViewSignInScreenCall,
  plan: WebViewSignInScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] with the fields it reads and returns the effects to run, in order. */
  fun send(
    action: WebViewSignInScreenAction,
    page: Boolean? = null,
    cookies: PageCookies? = null,
    outcome: SignInOutcome? = null,
  ): List<WebViewSignInScreenEffect> {
    val plan =
      planWebViewSignInScreen(
        WebViewSignInScreenRequest(
          state = state,
          action = action,
          finished = page == true,
          cloudflareBypassed = cookies?.cloudflareBypassed == true,
          signedIn = cookies?.signedIn == true,
          outcome = outcome,
        ),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: WebViewSignInScreenCall) =
      WebViewSignInScreenModel(
        call,
        planWebViewSignInScreen(
          WebViewSignInScreenRequest(action = WebViewSignInScreenAction.START),
          call,
        ),
      )
  }
}

/** The screen's state, kept for as long as the screen stays, as the original's was. */
@Composable
internal fun rememberWebViewSignInScreenModel(): WebViewSignInScreenModel {
  val call = LocalWebViewSignInScreenCall.current
  return remember { WebViewSignInScreenModel.start(call) }
}

/**
 * Runs the effects Rust returns for the `WebView` sign-in screen. It decides nothing: it reports
 * what happened, keeps the attempt's token and does only the part that needs Android.
 *
 * @param pages Whether the page stopped loading, each time that changes.
 * @param cookies Reads what the cookie store holds.
 * @param logFailure Logs a completion that failed, before it is reported, as the original did.
 */
internal class WebViewSignInController(
  private val model: WebViewSignInScreenModel,
  private val session: WebViewSignInSession,
  private val pages: Flow<Boolean>,
  private val cookies: () -> PageCookies,
  private val flushCookies: () -> Unit,
  private val disableDesktopSite: () -> Unit,
  private val destroyWebView: () -> Unit,
  private val popBack: () -> Unit,
  private val logFailure: (Throwable) -> Unit,
) {
  private var attempt: SessionAttempt? = null

  /** The screen's `LaunchedEffect` started; this runs until it is cancelled. */
  suspend fun launched() = run(model.send(WebViewSignInScreenAction.LAUNCHED))

  private suspend fun run(effects: List<WebViewSignInScreenEffect>) {
    for (effect in effects) {
      when (effect) {
        WebViewSignInScreenEffect.BEGIN_SIGN_IN -> {
          attempt = session.begin()
          run(model.send(WebViewSignInScreenAction.ATTEMPT_BEGUN))
        }
        WebViewSignInScreenEffect.WATCH_PAGES ->
          pages.collect { finished ->
            run(
              model.send(
                WebViewSignInScreenAction.PAGE_CHANGED,
                page = finished,
                cookies = cookies(),
              )
            )
          }
        WebViewSignInScreenEffect.DISABLE_DESKTOP_SITE -> disableDesktopSite()
        WebViewSignInScreenEffect.COMPLETE_SIGN_IN ->
          run(model.send(WebViewSignInScreenAction.SIGN_IN_FINISHED, outcome = complete()))
        WebViewSignInScreenEffect.DESTROY_WEB_VIEW -> destroyWebView()
        WebViewSignInScreenEffect.POP_BACK -> popBack()
      }
    }
  }

  private suspend fun complete(): SignInOutcome =
    try {
      flushCookies()
      if (session.complete(checkNotNull(attempt))) SignInOutcome.COMMITTED
      else SignInOutcome.SUPERSEDED
    } catch (error: CancellationException) {
      withContext(NonCancellable) {
        model.send(WebViewSignInScreenAction.SIGN_IN_FINISHED, outcome = SignInOutcome.CANCELLED)
      }
      throw error
    } catch (error: Exception) {
      logFailure(error)
      SignInOutcome.FAILED
    } catch (error: LinkageError) {
      logFailure(error)
      SignInOutcome.FAILED
    }
}
