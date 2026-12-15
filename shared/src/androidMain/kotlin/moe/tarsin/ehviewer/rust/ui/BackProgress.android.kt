package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberUpdatedState
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.NavigationEventTransitionState
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState

@Composable
internal actual fun backProgress(enabled: Boolean, onBack: () -> Unit): Float {
  val current = rememberUpdatedState(onBack)
  val state = rememberNavigationEventState(NavigationEventInfo.None)
  NavigationBackHandler(
    state = state,
    isBackEnabled = enabled,
    onBackCompleted = { current.value() },
  )
  return (state.transitionState as? NavigationEventTransitionState.InProgress)
    ?.latestEvent
    ?.progress ?: 0f
}
