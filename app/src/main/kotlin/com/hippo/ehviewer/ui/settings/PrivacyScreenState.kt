package com.hippo.ehviewer.ui.settings

import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.PrivacyScreenAction
import com.hippo.ehviewer.bridge.screen.PrivacyScreenCall
import com.hippo.ehviewer.bridge.screen.PrivacyScreenEffect
import com.hippo.ehviewer.bridge.screen.PrivacyScreenRequest
import com.hippo.ehviewer.bridge.screen.nativePrivacyScreen
import com.hippo.ehviewer.bridge.screen.planPrivacyScreen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job

/** The library call the privacy screen goes through; tests provide a wire table. */
internal val LocalPrivacyScreenCall =
  staticCompositionLocalOf<PrivacyScreenCall> { nativePrivacyScreen }

/**
 * Runs the effects Rust (`eh_domain::screen::privacy`) returns for the privacy screen. It decides
 * nothing: each method reports what happened, and each effect does only the part that needs
 * Android. The lock, its delay and the screenshot switch stay preference rows that `Settings`
 * backs.
 *
 * @param launch Starts a job in the screen's scope, where the original's click handler ran.
 * @param confirmClear Asks whether to clear the search history; throws a cancellation if not.
 * @param clearHistory Clears the search history.
 * @param showCleared Shows that the search history was cleared.
 */
internal class PrivacyController(
  private val call: PrivacyScreenCall,
  private val launch: (suspend CoroutineScope.() -> Unit) -> Job,
  private val confirmClear: suspend () -> Unit,
  private val clearHistory: suspend () -> Unit,
  private val showCleared: () -> Unit,
) {
  /** The clear search history row was clicked. */
  fun clearTapped() = launch { run(PrivacyScreenAction.CLEAR_TAPPED) }

  private suspend fun run(action: PrivacyScreenAction) {
    planPrivacyScreen(PrivacyScreenRequest(action = action), call).effects.forEach { effect ->
      when (effect) {
        PrivacyScreenEffect.CONFIRM_CLEAR -> {
          confirmClear()
          run(PrivacyScreenAction.CLEAR_CONFIRMED)
        }
        PrivacyScreenEffect.CLEAR_HISTORY -> clearHistory()
        PrivacyScreenEffect.SHOW_CLEARED -> showCleared()
      }
    }
  }
}
