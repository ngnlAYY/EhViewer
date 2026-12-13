package com.hippo.ehviewer.ui.login

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.SignInScreenAction
import com.hippo.ehviewer.bridge.screen.SignInScreenCall
import com.hippo.ehviewer.bridge.screen.SignInScreenEffect
import com.hippo.ehviewer.bridge.screen.SignInScreenEffectKind
import com.hippo.ehviewer.bridge.screen.SignInScreenOutcome
import com.hippo.ehviewer.bridge.screen.SignInScreenPlan
import com.hippo.ehviewer.bridge.screen.SignInScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeSignInScreen
import com.hippo.ehviewer.bridge.screen.planSignInScreen
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext

/** The library call the sign-in screen's state goes through; tests provide a wire table. */
internal val LocalSignInScreenCall =
  staticCompositionLocalOf<SignInScreenCall> { nativeSignInScreen }

/**
 * The sign-in screen's state, owned by Rust (`eh_domain::screen::sign_in`): the opaque bytes it
 * returned last and the view they render. Android saves the bytes with the screen's instance state.
 */
@Stable
internal class SignInScreenModel
private constructor(
  private val call: SignInScreenCall,
  plan: SignInScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] and returns the effects to run, in order. */
  fun send(
    action: SignInScreenAction,
    usernameEmpty: Boolean = false,
    passwordEmpty: Boolean = false,
    job: Long? = null,
    outcome: SignInScreenOutcome? = null,
  ): List<SignInScreenEffect> {
    val plan =
      planSignInScreen(
        SignInScreenRequest(
          state = state,
          action = action,
          usernameEmpty = usernameEmpty,
          passwordEmpty = passwordEmpty,
          job = job,
          outcome = outcome,
        ),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: SignInScreenCall) =
      SignInScreenModel(
        call,
        planSignInScreen(SignInScreenRequest(action = SignInScreenAction.START), call),
      )

    /** The screen Android recreated: Rust keeps the saved flags and drops the job. */
    fun restore(call: SignInScreenCall, saved: ByteArray) =
      SignInScreenModel(
        call,
        planSignInScreen(
          SignInScreenRequest(state = saved, action = SignInScreenAction.RESTORE),
          call,
        ),
      )

    fun saver(call: SignInScreenCall) =
      Saver<SignInScreenModel, ByteArray>(save = { it.state }, restore = { restore(call, it) })
  }
}

/** The sign-in screen's state, saved with the screen's instance state. */
@Composable
internal fun rememberSignInScreenModel(): SignInScreenModel {
  val call = LocalSignInScreenCall.current
  return rememberSaveable(saver = SignInScreenModel.saver(call)) { SignInScreenModel.start(call) }
}

/**
 * Runs the effects Rust returns for the sign-in screen. It decides nothing: each method reports
 * what happened, and each effect does only the part that needs Android.
 *
 * @param launch Starts a job off the main thread, as the original's `launchIO` did.
 * @param signInWithPassword Begins a session sign-in, signs in with the fields' text and hands the
 *   name to the session; false means the session moved on to another attempt.
 * @param awaitFailureDialog Shows the sign-in failure dialog for the error and waits until it
 *   closes.
 * @param ui Where answers are applied, as the original's `withUIContext` did.
 */
internal class SignInController(
  private val model: SignInScreenModel,
  private val launch: (suspend CoroutineScope.() -> Unit) -> Job,
  private val clearFocus: () -> Unit,
  private val signInWithPassword: suspend () -> Boolean,
  private val enterGuestMode: suspend () -> Unit,
  private val awaitFailureDialog: suspend (Throwable) -> Unit,
  private val browseRegistration: () -> Unit,
  private val navigateToWebView: () -> Unit,
  private val ui: CoroutineContext = Dispatchers.Main,
) {
  fun submit(usernameEmpty: Boolean, passwordEmpty: Boolean) =
    run(model.send(SignInScreenAction.SUBMIT, usernameEmpty, passwordEmpty))

  fun enterGuest() = run(model.send(SignInScreenAction.ENTER_GUEST))

  fun togglePasswordVisibility() = run(model.send(SignInScreenAction.TOGGLE_PASSWORD_VISIBILITY))

  fun openRegistration() = run(model.send(SignInScreenAction.OPEN_REGISTRATION))

  fun openWebView() = run(model.send(SignInScreenAction.OPEN_WEB_VIEW))

  private fun run(effects: List<SignInScreenEffect>) = effects.forEach { effect ->
    when (effect.kind) {
      SignInScreenEffectKind.CLEAR_FOCUS -> clearFocus()
      SignInScreenEffectKind.SET_PROGRESS_INDICATOR_VISIBLE -> Unit
      SignInScreenEffectKind.REQUEST_PASSWORD_SIGN_IN -> launch { signIn(effect.job!!) }
      SignInScreenEffectKind.REQUEST_GUEST -> launch { guest(effect.job!!) }
      SignInScreenEffectKind.SHOW_SIGN_IN_FAILURE ->
        error("A sign-in failure dialog needs the sign-in's error")
      SignInScreenEffectKind.OPEN_REGISTRATION -> browseRegistration()
      SignInScreenEffectKind.NAVIGATE_WEB_VIEW_SIGN_IN -> navigateToWebView()
    }
  }

  private suspend fun signIn(job: Long) {
    var failure: Throwable? = null
    val outcome =
      try {
        if (signInWithPassword()) SignInScreenOutcome.ACCEPTED else SignInScreenOutcome.OBSOLETE
      } catch (e: CancellationException) {
        withContext(NonCancellable + ui) { completed(job, SignInScreenOutcome.CANCELLED) }
        throw e
      } catch (e: Throwable) {
        failure = e
        SignInScreenOutcome.FAILED
      }
    withContext(ui) {
      model.send(SignInScreenAction.SIGN_IN_COMPLETED, job = job, outcome = outcome).forEach {
        if (it.kind == SignInScreenEffectKind.SHOW_SIGN_IN_FAILURE) {
          try {
            awaitFailureDialog(checkNotNull(failure))
          } finally {
            withContext(NonCancellable) {
              run(model.send(SignInScreenAction.FAILURE_DIALOG_COMPLETED, job = it.job))
            }
          }
        } else {
          run(listOf(it))
        }
      }
    }
  }

  private fun completed(job: Long, outcome: SignInScreenOutcome) =
    run(model.send(SignInScreenAction.SIGN_IN_COMPLETED, job = job, outcome = outcome))

  private suspend fun guest(job: Long) {
    try {
      enterGuestMode()
    } finally {
      withContext(NonCancellable + ui) {
        run(model.send(SignInScreenAction.GUEST_COMPLETED, job = job))
      }
    }
  }
}
