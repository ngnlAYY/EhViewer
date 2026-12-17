package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import moe.tarsin.ehviewer.rust.ui.backProgress

/** How long the buttons take to open, close, show and hide, in milliseconds. */
private const val FAB_MILLIS = 300

/** The rotation of the main button's icon while the buttons are closed, in degrees. */
private const val CLOSED_ROTATION = -135f

/** The easing of the predictive back gesture's progress. */
private val BackEasing = CubicBezierEasing(0.1f, 0.1f, 0f, 1f)

/** The space one small button takes in the column above the main button: its height and 16 dp. */
private val FabInterval = 56.dp

/** The gap between the main button and the nearest small one: half the difference in height. */
private val FabGap = 8.dp

/** The test tag of the main button. */
const val FAB_MAIN_TAG = "fab-main"

/** The test tag of a small button. */
fun fabTag(index: Int): String = "fab-$index"

/** The test tag of the area whose tap closes the open buttons. */
const val FAB_OUTSIDE_TAG = "fab-outside"

/**
 * The action buttons of a list: a main button that opens the small buttons of [icons] above it, the
 * first one the farthest. [hidden] scales the whole layout away; [onClick] gets the index of a
 * small button. While [expanded], system Back and its predictive gesture close the buttons through
 * [onExpandedChange]; the gesture's progress closes them in step. Where [closesOnTapOutside], a tap
 * anywhere else in the box closes them too, and the content under them takes no touch meanwhile.
 */
@Composable
fun BoxScope.FabLayout(
  icons: List<ImageVector>,
  expanded: Boolean,
  hidden: Boolean,
  onExpandedChange: (Boolean) -> Unit,
  onClick: (Int) -> Unit,
  modifier: Modifier = Modifier,
  closesOnTapOutside: Boolean = true,
) {
  if (expanded && closesOnTapOutside) {
    Spacer(
      Modifier.matchParentSize()
        .pointerInput(onExpandedChange) { detectTapGestures { onExpandedChange(false) } }
        .testTag(FAB_OUTSIDE_TAG)
    )
  }
  val gesture = backProgress(expanded) { onExpandedChange(false) }
  val opened = remember { Animatable(if (expanded) 1f else 0f) }
  LaunchedEffect(expanded, gesture) {
    if (gesture > 0f) {
      opened.snapTo(1f - BackEasing.transform(gesture))
    } else {
      opened.animateTo(if (expanded) 1f else 0f, tween(FAB_MILLIS))
    }
  }
  val fraction = opened.value
  val rotation = CLOSED_ROTATION * (1f - fraction)
  AnimatedVisibility(
    visible = !hidden,
    modifier = modifier,
    enter = scaleIn(tween(FAB_MILLIS)) + fadeIn(tween(FAB_MILLIS)),
    exit = scaleOut(tween(FAB_MILLIS)) + fadeOut(tween(FAB_MILLIS)),
  ) {
    Box(contentAlignment = Alignment.BottomEnd) {
      if (expanded || fraction > 0f) {
        icons.forEachIndexed { index, icon ->
          SmallFloatingActionButton(
            onClick = { onClick(index) },
            modifier =
              Modifier.padding(20.dp)
                .offset(y = -(FabInterval * (icons.size - index) + FabGap) * fraction)
                .alpha(fraction)
                .testTag(fabTag(index)),
          ) {
            Icon(icon, contentDescription = null)
          }
        }
      }
      FloatingActionButton(
        onClick = { onExpandedChange(!expanded) },
        modifier = Modifier.padding(16.dp).testTag(FAB_MAIN_TAG),
      ) {
        Icon(Icons.Default.Close, contentDescription = null, modifier = Modifier.rotate(rotation))
      }
    }
  }
}

/**
 * Whether the action buttons are hidden: they hide at once when [hidden] turns true and show again
 * as long after it turns false as they take to hide, as the original's lists delay them; [pinned]
 * (a selection that holds the buttons open) shows them at once.
 */
@Composable
fun delayedFabHidden(hidden: Boolean, pinned: Boolean = false): Boolean {
  val delayed by
    produceState(hidden, hidden, pinned) {
      if (!hidden && !pinned) delay(FAB_MILLIS.toLong())
      value = hidden
    }
  return delayed
}
