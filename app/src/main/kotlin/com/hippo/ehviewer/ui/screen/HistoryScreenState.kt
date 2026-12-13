package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.ehviewer.core.database.model.GalleryEntity
import com.hippo.ehviewer.bridge.screen.HistoryScreenAction
import com.hippo.ehviewer.bridge.screen.HistoryScreenCall
import com.hippo.ehviewer.bridge.screen.HistoryScreenEffect
import com.hippo.ehviewer.bridge.screen.HistoryScreenPlan
import com.hippo.ehviewer.bridge.screen.HistoryScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeHistoryScreen
import com.hippo.ehviewer.bridge.screen.planHistoryScreen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/** The library call the history screen's state goes through; tests provide a wire table. */
internal val LocalHistoryScreenCall =
  staticCompositionLocalOf<HistoryScreenCall> { nativeHistoryScreen }

/**
 * The history screen's state, owned by Rust (`eh_domain::screen::history`): the opaque bytes it
 * returned last and the view they render. Android saves the bytes with the screen's instance state,
 * as the original saved its keyword.
 */
@Stable
internal class HistoryScreenModel
private constructor(
  private val call: HistoryScreenCall,
  plan: HistoryScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] and returns the effects to run, in order. */
  fun send(action: HistoryScreenAction, keyword: String? = null): List<HistoryScreenEffect> {
    val plan =
      planHistoryScreen(
        HistoryScreenRequest(state = state, action = action, keyword = keyword),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: HistoryScreenCall) =
      HistoryScreenModel(
        call,
        planHistoryScreen(HistoryScreenRequest(action = HistoryScreenAction.START), call),
      )

    /** The screen Android recreated: Rust keeps the keyword. */
    fun restore(call: HistoryScreenCall, saved: ByteArray) =
      HistoryScreenModel(
        call,
        planHistoryScreen(
          HistoryScreenRequest(state = saved, action = HistoryScreenAction.RESTORE),
          call,
        ),
      )

    fun saver(call: HistoryScreenCall) =
      Saver<HistoryScreenModel, ByteArray>(save = { it.state }, restore = { restore(call, it) })
  }
}

/** The history screen's state, saved with the screen's instance state. */
@Composable
internal fun rememberHistoryScreenModel(): HistoryScreenModel {
  val call = LocalHistoryScreenCall.current
  return rememberSaveable(saver = HistoryScreenModel.saver(call)) { HistoryScreenModel.start(call) }
}

/**
 * Runs the effects Rust returns for the history screen. It decides nothing: each method reports
 * what happened, and each effect does only the part that needs Android, in [scope], the screen's.
 *
 * @param refreshList Reloads the list, which reads the model's search.
 * @param confirmClear Asks whether to clear the history; throws a cancellation if not.
 * @param clearHistory Clears the history.
 * @param deleteGallery Deletes the gallery it gets from the history.
 */
internal class HistoryController(
  private val model: HistoryScreenModel,
  private val scope: CoroutineScope,
  private val refreshList: () -> Unit,
  private val confirmClear: suspend () -> Unit,
  private val clearHistory: suspend () -> Unit,
  private val deleteGallery: suspend (GalleryEntity) -> Unit,
) {
  fun searchApplied(keyword: String) =
    dispatch(model.send(HistoryScreenAction.SEARCH_APPLIED, keyword = keyword))

  fun clearTapped() = dispatch(model.send(HistoryScreenAction.CLEAR_TAPPED))

  /** [info] was swiped away; returns once it left the history, as the swipe waits for that. */
  suspend fun galleryDismissed(info: GalleryEntity) =
    run(model.send(HistoryScreenAction.GALLERY_DISMISSED), info)

  private fun dispatch(effects: List<HistoryScreenEffect>) {
    if (effects.isNotEmpty()) {
      scope.launch(start = CoroutineStart.UNDISPATCHED) { run(effects) }
    }
  }

  private suspend fun run(effects: List<HistoryScreenEffect>, target: GalleryEntity? = null) {
    for (effect in effects) {
      when (effect) {
        HistoryScreenEffect.REFRESH_LIST -> refreshList()
        HistoryScreenEffect.CONFIRM_CLEAR -> {
          confirmClear()
          run(model.send(HistoryScreenAction.CLEAR_CONFIRMED))
        }
        HistoryScreenEffect.CLEAR_HISTORY -> clearHistory()
        HistoryScreenEffect.DELETE_GALLERY -> deleteGallery(checkNotNull(target))
      }
    }
  }
}
