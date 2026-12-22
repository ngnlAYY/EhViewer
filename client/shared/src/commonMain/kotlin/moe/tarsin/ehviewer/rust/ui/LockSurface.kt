package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.zIndex

/**
 * The keys the lock leaves to the system: leaving the application, the keys that stand in for back,
 * the volume and media playback. Android acts on several of them only when the window leaves them
 * unhandled, and none moves the focus into the covered content or activates it.
 */
private val SystemKeys =
  setOf(
    Key.Back,
    Key.Escape,
    Key.ButtonB,
    Key.VolumeUp,
    Key.VolumeDown,
    Key.VolumeMute,
    Key.HeadsetHook,
    Key.MediaPlay,
    Key.MediaPause,
    Key.MediaPlayPause,
    Key.MediaStop,
    Key.MediaNext,
    Key.MediaPrevious,
    Key.MediaRewind,
    Key.MediaFastForward,
    Key.MediaRecord,
  )

/** Keeps the focus from entering what this modifies while the application is [locked]. */
@Composable
internal fun Modifier.closedWhileLocked(locked: Boolean): Modifier {
  val current by rememberUpdatedState(locked)
  return focusProperties { onEnter = { if (current) cancelFocusChange() } }.focusGroup()
}

/**
 * The opaque surface the application lock draws over the drawer and the screens while it covers the
 * application; it takes their touches, and each time the window gains focus it asks Rust for the
 * authentication.
 */
@Composable
internal fun LockSurface(session: ShellSession) {
  val window = LocalWindowInfo.current
  LaunchedEffect(window) {
    snapshotFlow { window.isWindowFocused }
      .collect { focused -> if (focused) session.lockFocused() }
  }
  Surface(Modifier.fillMaxSize().zIndex(1f).testTag(LOCK_TAG)) {}
}

/**
 * Takes the focus, and with it the keys of a keyboard or D-pad, while the application is [locked].
 * It keeps the focus once the lock lifts, until a screen or a key moves it: were the focused node
 * to leave, the platform could give the focus to the first text field, which opens its search bar.
 */
@Composable
internal fun LockFocus(locked: Boolean) {
  val focus = remember { FocusRequester() }
  var held by remember { mutableStateOf(false) }
  LaunchedEffect(locked) { if (locked) focus.requestFocus() }
  Box(
    Modifier.focusRequester(focus)
      .focusProperties { canFocus = locked || held }
      .onFocusChanged { held = it.isFocused }
      .onPreviewKeyEvent { locked && it.key !in SystemKeys }
      .focusable()
  )
}
