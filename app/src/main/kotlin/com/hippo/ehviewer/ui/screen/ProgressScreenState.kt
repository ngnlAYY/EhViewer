package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.ProgressScreenAction
import com.hippo.ehviewer.bridge.screen.ProgressScreenCall
import com.hippo.ehviewer.bridge.screen.ProgressScreenEffect
import com.hippo.ehviewer.bridge.screen.ProgressScreenEffectKind
import com.hippo.ehviewer.bridge.screen.ProgressScreenOutcome
import com.hippo.ehviewer.bridge.screen.ProgressScreenPlan
import com.hippo.ehviewer.bridge.screen.ProgressScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeProgressScreen
import com.hippo.ehviewer.bridge.screen.planProgressScreen
import com.hippo.ehviewer.client.EhEngine
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext

/** The library call the progress screen's state goes through; tests provide a wire table. */
internal val LocalProgressScreenCall =
  staticCompositionLocalOf<ProgressScreenCall> { nativeProgressScreen }

/** How the progress screen asks for a gallery's token; tests provide a fake. */
internal val LocalGalleryTokenRequest =
  staticCompositionLocalOf<suspend (gid: Long, token: String, page: Int) -> String> {
    { gid, token, page -> EhEngine.getGalleryToken(gid, token, page) }
  }

/**
 * The progress screen's state, owned by Rust (`eh_domain::screen::progress`): the opaque bytes it
 * returned last and the view they render. Android saves the bytes with the screen's instance state.
 */
@Stable
internal class ProgressScreenModel
private constructor(
  private val call: ProgressScreenCall,
  plan: ProgressScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] and returns the effects to run, in order. */
  fun send(
    action: ProgressScreenAction,
    message: String? = null,
    job: Long? = null,
    outcome: ProgressScreenOutcome? = null,
  ): List<ProgressScreenEffect> {
    val plan =
      planProgressScreen(
        ProgressScreenRequest(
          state = state,
          action = action,
          message = message,
          messageBlank = message?.isBlank() == true,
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
    fun start(call: ProgressScreenCall, gid: Long, token: String, page: Int) =
      ProgressScreenModel(
        call,
        planProgressScreen(
          ProgressScreenRequest(
            action = ProgressScreenAction.START,
            gid = gid,
            token = token,
            page = page,
          ),
          call,
        ),
      )

    /** The screen Android recreated: Rust keeps the saved error and drops the request. */
    fun restore(call: ProgressScreenCall, saved: ByteArray) =
      ProgressScreenModel(
        call,
        planProgressScreen(
          ProgressScreenRequest(state = saved, action = ProgressScreenAction.RESTORE),
          call,
        ),
      )

    fun saver(call: ProgressScreenCall) =
      Saver<ProgressScreenModel, ByteArray>(save = { it.state }, restore = { restore(call, it) })
  }
}

/** The progress screen's state for a link, saved with the screen's instance state. */
@Composable
internal fun rememberProgressScreenModel(gid: Long, token: String, page: Int): ProgressScreenModel {
  val call = LocalProgressScreenCall.current
  return rememberSaveable(saver = ProgressScreenModel.saver(call)) {
    ProgressScreenModel.start(call, gid, token, page)
  }
}

/**
 * Runs the effects Rust returns for the progress screen. It decides nothing: each method reports
 * what happened, and each effect does only the part that needs Android.
 *
 * @param launch Starts a job in the screen's composition, where the original's effect ran.
 * @param requestToken Asks for the link's gallery token.
 * @param describe The text a failed request shows.
 * @param openGallery Replaces the screen with the gallery for the token.
 */
internal class ProgressController(
  private val model: ProgressScreenModel,
  private val launch: (suspend CoroutineScope.() -> Unit) -> Job,
  private val requestToken: suspend () -> String,
  private val describe: (Throwable) -> String,
  private val openGallery: suspend (String) -> Unit,
) {
  /** The screen entered the composition; [invalid] is the text an invalid link shows. */
  fun launched(invalid: String) = run(model.send(ProgressScreenAction.LAUNCHED, message = invalid))

  /** The shown error was clicked; [invalid] is the text an invalid link shows. */
  fun retry(invalid: String) = run(model.send(ProgressScreenAction.RETRY, message = invalid))

  private fun run(effects: List<ProgressScreenEffect>) = effects.forEach { effect ->
    when (effect.kind) {
      ProgressScreenEffectKind.REQUEST_TOKEN -> launch { request(effect.job) }
      ProgressScreenEffectKind.OPEN_GALLERY -> error("Opening the gallery needs a request's token")
    }
  }

  private suspend fun request(job: Long) {
    val token =
      try {
        requestToken()
      } catch (e: CancellationException) {
        withContext(NonCancellable) { completed(job, ProgressScreenOutcome.CANCELLED) }
        throw e
      } catch (e: Throwable) {
        completed(job, ProgressScreenOutcome.FAILED, describe(e))
        return
      }
    completed(job, ProgressScreenOutcome.ACCEPTED).forEach {
      when (it.kind) {
        ProgressScreenEffectKind.OPEN_GALLERY -> openGallery(token)
        ProgressScreenEffectKind.REQUEST_TOKEN -> run(listOf(it))
      }
    }
  }

  private fun completed(job: Long, outcome: ProgressScreenOutcome, message: String? = null) =
    model.send(ProgressScreenAction.TOKEN_COMPLETED, message, job, outcome)
}
