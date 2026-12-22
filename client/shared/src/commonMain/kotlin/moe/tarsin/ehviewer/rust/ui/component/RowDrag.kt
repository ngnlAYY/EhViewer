package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/** How high a dragged row is lifted, as the shadow elevation of its card. */
private val DraggedElevation = 8.dp

/** How high a resting row is lifted. */
val RestingElevation = 1.dp

/**
 * The drag of one row of a column of equally high rows by its handle: the row follows the finger,
 * the rows it passes move aside by one row, and a drop reports the row's new place. [haptics] ticks
 * when the drag starts, at each row the dragged one passes and when it ends.
 */
@Stable
class RowDrag(private val haptics: HapticFeedback) {
  /** The index of the row being dragged, or -1. */
  var dragged by mutableIntStateOf(-1)
    private set

  private var offset by mutableFloatStateOf(0f)

  /** The height of a row, in pixels; the rows report it as they are laid out. */
  var rowHeight by mutableFloatStateOf(1f)

  private fun target(count: Int): Int =
    if (dragged < 0) -1 else (dragged + (offset / rowHeight).roundToInt()).coerceIn(0 until count)

  /** How far the row at [index] is shifted from its place, in pixels, among [count] rows. */
  fun shift(index: Int, count: Int): Float {
    val target = target(count)
    return when {
      index == dragged -> offset
      dragged in 0 until index && index <= target -> -rowHeight
      dragged > index && index >= target && dragged >= 0 -> rowHeight
      else -> 0f
    }
  }

  /** The modifier of the handle of the row at [index] among [count] rows; [onMove] gets a drop. */
  fun handle(index: Int, count: Int, onMove: (from: Int, to: Int) -> Unit): Modifier =
    Modifier.pointerInput(count, index) {
      detectDragGestures(
        onDragStart = {
          dragged = index
          offset = 0f
          haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
        },
        onDragEnd = {
          val drop = target(count)
          val from = dragged
          dragged = -1
          haptics.performHapticFeedback(HapticFeedbackType.GestureEnd)
          if (drop != from) onMove(from, drop)
        },
        onDragCancel = {
          dragged = -1
          haptics.performHapticFeedback(HapticFeedbackType.GestureEnd)
        },
      ) { change, amount ->
        change.consume()
        val passed = target(count)
        offset += amount.y
        if (target(count) != passed) {
          haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
        }
      }
    }
}

/** A [RowDrag] with the platform's haptic feedback. */
@Composable
fun rememberRowDrag(): RowDrag {
  val haptics = LocalHapticFeedback.current
  return remember(haptics) { RowDrag(haptics) }
}

/** A row that is swiped to the start to delete it; it springs back, the question follows. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Swipeable(
  onSwipe: () -> Unit,
  modifier: Modifier = Modifier,
  content: @Composable () -> Unit,
) {
  val state = rememberSwipeToDismissBoxState()
  val scope = rememberCoroutineScope()
  SwipeToDismissBox(
    state = state,
    backgroundContent = {},
    modifier = modifier,
    enableDismissFromStartToEnd = false,
    onDismiss = { value ->
      if (value == SwipeToDismissBoxValue.EndToStart) onSwipe()
      scope.launch { state.reset() }
    },
  ) {
    content()
  }
}

/**
 * The row at [index] among the [count] rows [drag] reorders, which a swipe to the start deletes.
 * [row] draws it with the modifier that moves it with a drag and the elevation that lifts it while
 * it is the dragged one.
 */
@Composable
fun LazyItemScope.DraggableRow(
  drag: RowDrag,
  index: Int,
  count: Int,
  onSwipe: () -> Unit,
  row: @Composable (Modifier, Dp) -> Unit,
) {
  Swipeable(onSwipe = onSwipe, modifier = draggedItemAnimation()) {
    val elevation by
      animateDpAsState(if (index == drag.dragged) DraggedElevation else RestingElevation)
    row(
      Modifier.onSizeChanged { drag.rowHeight = it.height.toFloat().coerceAtLeast(1f) }
        .graphicsLayer { translationY = drag.shift(index, count) },
      elevation,
    )
  }
}
