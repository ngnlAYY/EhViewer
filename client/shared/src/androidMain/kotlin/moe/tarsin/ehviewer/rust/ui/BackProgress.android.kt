package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.NavigationEventTransitionState
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState

@Composable
internal actual fun backProgress(enabled: Boolean, onBack: () -> Unit): State<Float> {
  val current = rememberNavigationEventState(NavigationEventInfo.None)
  NavigationBackHandler(
    state = current,
    isBackEnabled = enabled,
    onBackCompleted = onBack,
  )
  return remember(current) {
    derivedStateOf {
      (current.transitionState as? NavigationEventTransitionState.InProgress)?.latestEvent?.progress
        ?: 0f
    }
  }
}
