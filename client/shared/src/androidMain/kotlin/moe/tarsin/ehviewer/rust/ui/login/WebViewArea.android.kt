package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import moe.tarsin.ehviewer.rust.ui.LocalSnackbarFabPadding
import uniffi.ehviewer.PageArea

/** The empty rectangle, which hides the platform's page. */
private val HiddenArea = PageArea(left = 0, top = 0, width = 0, height = 0)

/**
 * The platform's page lies above the whole composition, so nothing drawn here covers it: the
 * rectangle ends above the root's snackbar while one shows, and an empty rectangle hides the page
 * while the application is locked and once this leaves the composition.
 */
@Composable
actual fun WebViewArea(onArea: (PageArea) -> Unit, modifier: Modifier) {
  val locked = LocalApplicationLocked.current
  val currentlyLocked by rememberUpdatedState(locked)
  val report by rememberUpdatedState(onArea)
  var laidOut by remember { mutableStateOf<PageArea?>(null) }
  // The host's height counts from the window's bottom; this area may already end above it.
  val snackbar = LocalSnackbarFabPadding.current
  var gap by remember { mutableIntStateOf(0) }
  val covered =
    with(LocalDensity.current) { (snackbar.value.roundToPx() - gap).coerceAtLeast(0).toDp() }
  Box(
    modifier.onGloballyPositioned { coordinates ->
      gap =
        coordinates.findRootCoordinates().size.height - coordinates.boundsInWindow().bottom.toInt()
    }
  ) {
    Box(
      Modifier.fillMaxSize().padding(bottom = covered).onGloballyPositioned { coordinates ->
        val bounds = coordinates.boundsInWindow()
        val area =
          PageArea(
            left = bounds.left.toInt(),
            top = bounds.top.toInt(),
            width = bounds.width.toInt(),
            height = bounds.height.toInt(),
          )
        laidOut = area
        report(if (currentlyLocked) HiddenArea else area)
      }
    )
  }
  // Unlocking moves nothing, so the layout does not report the rectangle again by itself.
  DisposableEffect(locked) {
    laidOut?.let { report(if (locked) HiddenArea else it) }
    onDispose {}
  }
  DisposableEffect(Unit) { onDispose { if (laidOut != null) report(HiddenArea) } }
}
