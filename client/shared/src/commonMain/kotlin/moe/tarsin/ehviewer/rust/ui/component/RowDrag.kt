package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LocalPinnableContainer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** How high a dragged row is lifted, as the shadow elevation of its card. */
private val DraggedElevation = 8.dp

/** How high a resting row is lifted. */
val RestingElevation = 1.dp

/** How many rows a second the list scrolls while the dragged row is at one of its edges. */
private const val EDGE_ROWS_PER_SECOND = 8f

private const val NANOS_PER_SECOND = 1e9f

/**
 * The drag of one row of a column of equally high rows by its handle: the row follows the finger,
 * the rows it passes move aside by one row, and a drop reports the row's new place. While the row
 * is held past an edge of the [list] the list scrolls under it. The rows that are dragged start
 * after the [leading] items of the list. [haptics] ticks when the drag starts, at each row the
 * dragged one passes and when it ends.
 */
@Stable
class RowDrag(
  private val haptics: HapticFeedback,
  private val list: LazyListState,
  private val leading: Int,
) {
  /** The index of the row being dragged, or -1. */
  var dragged by mutableIntStateOf(-1)
    private set

  /** How far the dragged row is from its place in the list. */
  private var offset by mutableFloatStateOf(0f)

  /** The part of [offset] that the finger moved; the rest the list scrolled. */
  private var finger by mutableFloatStateOf(0f)

  private var rows = 0

  /** The height of a row, in pixels; the rows report it as they are laid out. */
  var rowHeight by mutableFloatStateOf(1f)

  private fun target(count: Int): Int =
    if (dragged < 0) -1 else (dragged + (offset / rowHeight).roundToInt()).coerceIn(0 until count)

  /** How far the row at [index] is shifted from its place, in pixels, among [count] rows. */
  fun shift(index: Int, count: Int): Float {
    val target = target(count)
    return when {
      index == dragged -> offset - placement()
      dragged in 0 until index && index <= target -> -rowHeight
      dragged > index && index >= target && dragged >= 0 -> rowHeight
      else -> 0f
    }
  }

  /**
   * How far the list placed the dragged item from its place in the column: while it is scrolled out
   * of view the pinned item is put next to the items that show.
   */
  private fun placement(): Float {
    val shown = list.layoutInfo.visibleItemsInfo
    if (shown.isEmpty()) return 0f
    val item = leading + dragged
    return when {
      item < shown.first().index -> (shown.first().index - 1 - item) * rowHeight
      item > shown.last().index -> (shown.last().index + 1 - item) * rowHeight
      else -> 0f
    }
  }

  /**
   * The direction the list scrolls in: 1 while the finger has moved the dragged row down past the
   * list's end, -1 while it has moved it up past the start, else 0.
   */
  private fun edge(): Int {
    val layout = list.layoutInfo
    val first = layout.visibleItemsInfo.firstOrNull()
    if (dragged < 0 || first == null) return 0
    val top = first.offset + (leading + dragged - first.index) * rowHeight + offset
    return when {
      finger > 0f && top + rowHeight > layout.viewportEndOffset - layout.afterContentPadding -> 1
      finger < 0f && top < 0f -> -1
      else -> 0
    }
  }

  /** Moves the dragged row by [by] pixels. */
  private fun move(by: Float) {
    val passed = target(rows)
    offset += by
    if (target(rows) != passed) {
      haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
    }
  }

  /** Scrolls the list each frame while the dragged row is at one of its edges. */
  internal suspend fun scrollAtEdges() {
    snapshotFlow { edge() }
      .collectLatest { direction ->
        if (direction == 0) return@collectLatest
        var last = withFrameNanos { it }
        do {
          val now = withFrameNanos { it }
          val seconds = (now - last) / NANOS_PER_SECOND
          last = now
          val step = direction * rowHeight * EDGE_ROWS_PER_SECOND * seconds
          val scrolled = list.scrollBy(step)
          move(scrolled)
          // The list is at its end when it takes none of a step.
        } while (step == 0f || scrolled != 0f)
      }
  }

  /** The modifier of the handle of the row at [index] among [count] rows; [onMove] gets a drop. */
  fun handle(index: Int, count: Int, onMove: (from: Int, to: Int) -> Unit): Modifier =
    Modifier.pointerInput(count, index) {
      detectDragGestures(
        onDragStart = {
          dragged = index
          rows = count
          offset = 0f
          finger = 0f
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
        finger += amount.y
        move(amount.y)
      }
    }
}

/** A [RowDrag] over the rows of [list] after its [leading] items, with the platform's haptics. */
@Composable
fun rememberRowDrag(list: LazyListState, leading: Int = 0): RowDrag {
  val haptics = LocalHapticFeedback.current
  val drag = remember(haptics, list, leading) { RowDrag(haptics, list, leading) }
  LaunchedEffect(drag) { drag.scrollAtEdges() }
  return drag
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
  val dragging = index == drag.dragged
  // The list disposes the items it scrolls out of view, and with them the gesture, unless pinned.
  val pinnable = LocalPinnableContainer.current
  DisposableEffect(pinnable, dragging) {
    val pinned = if (dragging) pinnable?.pin() else null
    onDispose { pinned?.release() }
  }
  // Drawn over the rows it passes, those below it too.
  val above = Modifier.zIndex(if (dragging) 1f else 0f)
  Swipeable(onSwipe = onSwipe, modifier = above.then(draggedItemAnimation())) {
    val elevation by animateDpAsState(if (dragging) DraggedElevation else RestingElevation)
    row(
      Modifier.onSizeChanged { drag.rowHeight = it.height.toFloat().coerceAtLeast(1f) }
        .graphicsLayer { translationY = drag.shift(index, count) },
      elevation,
    )
  }
}
