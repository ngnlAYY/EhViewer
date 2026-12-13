package com.hippo.ehviewer.ui

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.SecurityScreenAction
import com.hippo.ehviewer.bridge.screen.SecurityScreenCall
import com.hippo.ehviewer.bridge.screen.SecurityScreenEffect
import com.hippo.ehviewer.bridge.screen.SecurityScreenPlan
import com.hippo.ehviewer.bridge.screen.SecurityScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeSecurityScreen
import com.hippo.ehviewer.bridge.screen.planSecurityScreen

/** The library call the app lock's state goes through; tests provide a wire table. */
internal val LocalSecurityScreenCall =
  staticCompositionLocalOf<SecurityScreenCall> { nativeSecurityScreen }

/**
 * The app lock's state, owned by Rust (`eh_domain::screen::security`): the opaque bytes it returned
 * last and the view they render. Like the original's values, it lives in `remember`, so a recreated
 * activity starts a new lock.
 */
@Stable
internal class SecurityScreenModel
private constructor(
  private val call: SecurityScreenCall,
  plan: SecurityScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] with the fields it reads and returns the effects to run, in order. */
  fun send(
    action: SecurityScreenAction,
    security: Boolean = false,
    delayMinutes: Int? = null,
    now: Long? = null,
    succeeded: Boolean = false,
  ): List<SecurityScreenEffect> {
    val plan =
      planSecurityScreen(
        SecurityScreenRequest(
          state = state,
          action = action,
          security = security,
          delayMinutes = delayMinutes,
          now = now,
          succeeded = succeeded,
        ),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    /** A new lock: closed when [security] is enabled; [now] is when it was created. */
    fun start(call: SecurityScreenCall, security: Boolean, now: Long) =
      SecurityScreenModel(
        call,
        planSecurityScreen(
          SecurityScreenRequest(
            action = SecurityScreenAction.START,
            security = security,
            now = now,
          ),
          call,
        ),
      )
  }
}

/**
 * Runs the effects Rust returns for the app lock. It decides nothing: each method reports what
 * happened, and each effect does only the part that needs Android.
 *
 * @param now Reads Android's monotonic time in nanoseconds, the clock of the original's
 *   `TimeSource.Monotonic`.
 * @param launchAuthentication Starts the system authentication, which reports to
 *   [authenticationFinished].
 * @param reportError Reports a failed authentication, as the original's `onError` did.
 */
internal class SecurityController(
  private val model: SecurityScreenModel,
  private val now: () -> Long,
  private val launchAuthentication: () -> Unit,
  private val reportError: () -> Unit,
) {
  fun resumed(security: Boolean, delayMinutes: Int) =
    run(
      model.send(
        SecurityScreenAction.RESUMED,
        security = security,
        delayMinutes = delayMinutes,
        now = now(),
      )
    )

  fun paused() = run(model.send(SecurityScreenAction.PAUSED, now = now()))

  fun windowFocused() = run(model.send(SecurityScreenAction.WINDOW_FOCUSED))

  fun authenticationFinished(succeeded: Boolean) =
    run(model.send(SecurityScreenAction.AUTHENTICATION_FINISHED, succeeded = succeeded))

  private fun run(effects: List<SecurityScreenEffect>) = effects.forEach { effect ->
    when (effect) {
      SecurityScreenEffect.LAUNCH_AUTHENTICATION -> launchAuthentication()
      SecurityScreenEffect.REPORT_ERROR -> reportError()
    }
  }
}
