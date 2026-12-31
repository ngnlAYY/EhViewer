package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListLayoutInfo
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
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlin.math.abs
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

private val DraggedElevation = 8.dp

val RestingElevation = 1.dp

private const val EDGE_ROWS_PER_SECOND = 8f

private const val NANOS_PER_SECOND = 1e9f

/**
 * The drag of one row of a column by its handle: the row follows the finger, the rows it passes
 * move aside by its height, and a drop reports the row's new place. While the row is held past an
 * edge of the [list] the list scrolls under it. The rows that are dragged start after the [leading]
 * items of the list. [haptics] ticks when the drag starts, at each row the dragged one passes and
 * when it ends.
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

  /** The heights of the list's items that showed during the drag, by their index in the list. */
  private val heights = HashMap<Int, Int>()

  /** The place of the dragged row among the items of the list. */
  private val item
    get() = leading + dragged

  /**
   * The height of the list's item at [index], in pixels. The dragged row passes only items that
   * showed; the height of any other is taken to be its own.
   */
  private fun height(index: Int): Float = (heights[index] ?: heights[item] ?: 1).toFloat()

  /** The heights of the items at [indices] together. */
  private fun span(indices: IntRange): Float =
    indices.fold(0f) { sum, index -> sum + height(index) }

  /** The layout of the list, whose heights are noted. */
  private fun layout(): LazyListLayoutInfo {
    val layout = list.layoutInfo
    for (shown in layout.visibleItemsInfo) heights[shown.index] = shown.size
    return layout
  }

  /** The place a drop gives the dragged row: past each row it covers more than half of. */
  private fun target(count: Int): Int {
    if (dragged < 0) return -1
    layout()
    var place = dragged
    var left = abs(offset)
    val step = if (offset < 0f) -1 else 1
    while (place + step in 0 until count) {
      val passed = height(leading + place + step)
      if (left <= passed / 2) break
      left -= passed
      place += step
    }
    return place
  }

  /** How far the row at [index] is shifted from its place, in pixels, among [count] rows. */
  fun shift(index: Int, count: Int): Float {
    if (dragged < 0) return 0f
    val target = target(count)
    return when (index) {
      dragged -> offset - placement()
      in dragged + 1..target -> -height(item)
      in target until dragged -> height(item)
      else -> 0f
    }
  }

  /**
   * How far the list placed the dragged item from its place in the column: while it is scrolled out
   * of view the pinned item is put next to the items that show.
   */
  private fun placement(): Float {
    val shown = layout().visibleItemsInfo
    if (shown.isEmpty()) return 0f
    return when {
      item < shown.first().index -> span(item + 1 until shown.first().index)
      item > shown.last().index -> -span(shown.last().index + 1 until item)
      else -> 0f
    }
  }

  /**
   * The direction the list scrolls in: 1 while the finger has moved the dragged row down past the
   * list's end, -1 while it has moved it up past the start, else 0.
   */
  private fun edge(): Int {
    if (dragged < 0) return 0
    val layout = layout()
    val first = layout.visibleItemsInfo.firstOrNull() ?: return 0
    val top = first.offset + span(first.index until item) - span(item until first.index) + offset
    return when {
      finger > 0f && top + height(item) > layout.viewportEndOffset - layout.afterContentPadding -> 1
      finger < 0f && top < 0f -> -1
      else -> 0
    }
  }

  private fun move(by: Float) {
    val passed = target(rows)
    offset += by
    if (target(rows) != passed) {
      haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
    }
  }

  internal suspend fun scrollAtEdges() {
    snapshotFlow { edge() }
      .collectLatest { direction ->
        if (direction == 0) return@collectLatest
        var last = withFrameNanos { it }
        do {
          val now = withFrameNanos { it }
          val seconds = (now - last) / NANOS_PER_SECOND
          last = now
          val step = direction * height(item) * EDGE_ROWS_PER_SECOND * seconds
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
          heights.clear()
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
    row(Modifier.graphicsLayer { translationY = drag.shift(index, count) }, elevation)
  }
}
