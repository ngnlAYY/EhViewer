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
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import moe.tarsin.ehviewer.rust.ui.backProgress

/** How long the buttons take to open, close, show and hide, in milliseconds. */
private const val FAB_MILLIS = 300

/** The rotation of the main button's icon while the buttons are closed, in degrees. */
private const val CLOSED_ROTATION = -135f

/** The easing of the predictive back gesture's progress. */
internal val BackEasing = CubicBezierEasing(0.1f, 0.1f, 0f, 1f)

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
  LaunchedEffect(expanded) {
    snapshotFlow { gesture.value }
      .collectLatest { progress ->
        if (progress > 0f) {
          opened.snapTo(1f - BackEasing.transform(progress))
        } else {
          opened.animateTo(if (expanded) 1f else 0f, tween(FAB_MILLIS))
        }
      }
  }
  val showSmall by remember { derivedStateOf { opened.value > 0f } }
  val density = LocalDensity.current
  AnimatedVisibility(
    visible = !hidden,
    modifier = modifier,
    enter = scaleIn(tween(FAB_MILLIS)) + fadeIn(tween(FAB_MILLIS)),
    exit = scaleOut(tween(FAB_MILLIS)) + fadeOut(tween(FAB_MILLIS)),
  ) {
    Box(contentAlignment = Alignment.BottomEnd) {
      if (expanded || showSmall) {
        icons.forEachIndexed { index, icon ->
          val stepPx = with(density) { (FabInterval * (icons.size - index) + FabGap).toPx() }
          SmallFloatingActionButton(
            onClick = { onClick(index) },
            modifier =
              Modifier.padding(20.dp)
                .offset { IntOffset(0, (-stepPx * opened.value).roundToInt()) }
                .graphicsLayer { alpha = opened.value }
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
        Icon(
          Icons.Default.Close,
          contentDescription = null,
          modifier = Modifier.graphicsLayer { rotationZ = CLOSED_ROTATION * (1f - opened.value) },
        )
      }
    }
  }
}

/**
 * Whether the action buttons are hidden: they hide at once when [hidden] turns true and show again
 * after [FAB_MILLIS] once it turns false; [pinned] (a selection that holds the buttons open) shows
 * them at once.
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

/**
 * Remembers a [NestedScrollConnection] that hides the FAB when the user scrolls down past touch
 * slop and shows it again on an upward scroll.
 */
@Composable
fun rememberFabHideConnection(
  hidden: Boolean,
  onHiddenChange: (Boolean) -> Unit,
): NestedScrollConnection {
  val slop = LocalViewConfiguration.current.touchSlop
  val currentHidden by rememberUpdatedState(hidden)
  val currentCallback by rememberUpdatedState(onHiddenChange)
  return remember(slop) {
    object : NestedScrollConnection {
      override fun onPostScroll(
        consumed: Offset,
        available: Offset,
        source: NestedScrollSource,
      ): Offset {
        val dy = -consumed.y
        if (dy >= slop && !currentHidden) currentCallback(true)
        if (dy <= -slop / 2 && currentHidden) currentCallback(false)
        return Offset.Zero
      }
    }
  }
}
