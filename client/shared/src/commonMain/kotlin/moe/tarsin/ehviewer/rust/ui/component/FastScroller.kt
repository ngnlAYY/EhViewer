package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridScope
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

private val ThumbThickness = 8.dp
private val ThumbLength = 48.dp
private val ThumbPadding = 8.dp
private const val FADE_MILLIS = 250
private const val HIDE_DELAY_MILLIS = 2000

/** The test tag of the fast scroller's thumb. */
const val FAST_SCROLL_THUMB_TAG = "fast-scroll-thumb"

/** What the fast scroller reads of a lazy layout's state and the move it makes. */
internal interface ScrollMetrics {
  /** The number of items the layout holds. */
  val total: Int

  /** The number of items that show. */
  val visible: Int

  /** The index of the first item that shows. */
  val first: Int

  /** How much of the first item that shows is scrolled off, from 0 to 1. */
  val partial: Float

  /** Whether the layout scrolls. */
  val scrolling: Boolean

  /** Moves the layout to the item at [index]. */
  suspend fun scrollTo(index: Int)
}

private class ListMetrics(private val state: LazyListState) : ScrollMetrics {
  override val total
    get() = state.layoutInfo.totalItemsCount

  override val visible
    get() = state.layoutInfo.visibleItemsInfo.size

  override val first
    get() = state.firstVisibleItemIndex

  override val partial: Float
    get() {
      val item = state.layoutInfo.visibleItemsInfo.firstOrNull() ?: return 0f
      return if (item.size > 0) -item.offset.toFloat() / item.size else 0f
    }

  override val scrolling
    get() = state.isScrollInProgress

  override suspend fun scrollTo(index: Int) = state.scrollToItem(index)
}

private class GridMetrics(private val state: LazyGridState) : ScrollMetrics {
  override val total
    get() = state.layoutInfo.totalItemsCount

  override val visible
    get() = state.layoutInfo.visibleItemsInfo.size

  override val first
    get() = state.firstVisibleItemIndex

  override val partial: Float
    get() {
      val item = state.layoutInfo.visibleItemsInfo.firstOrNull() ?: return 0f
      return if (item.size.height > 0) -item.offset.y.toFloat() / item.size.height else 0f
    }

  override val scrolling
    get() = state.isScrollInProgress

  override suspend fun scrollTo(index: Int) = state.scrollToItem(index)
}

private class StaggeredMetrics(private val state: LazyStaggeredGridState) : ScrollMetrics {
  override val total
    get() = state.layoutInfo.totalItemsCount

  override val visible
    get() = state.layoutInfo.visibleItemsInfo.size

  override val first
    get() = state.firstVisibleItemIndex

  override val partial: Float
    get() {
      val item = state.layoutInfo.visibleItemsInfo.firstOrNull() ?: return 0f
      return if (item.size.height > 0) -item.offset.y.toFloat() / item.size.height else 0f
    }

  override val scrolling
    get() = state.isScrollInProgress

  override suspend fun scrollTo(index: Int) = state.scrollToItem(index)
}

/**
 * A lazy column with a fast scroller: a thumb that shows while the list scrolls or the thumb is
 * dragged, and that moves the list to the item at the thumb's position when dragged. The [modifier]
 * lays out the whole and the [listModifier] the list.
 */
@Composable
fun FastScrollLazyColumn(
  modifier: Modifier = Modifier,
  listModifier: Modifier = Modifier,
  state: LazyListState = rememberLazyListState(),
  contentPadding: PaddingValues = PaddingValues(0.dp),
  verticalArrangement: Arrangement.Vertical = Arrangement.Top,
  content: LazyListScope.() -> Unit,
) {
  Box(modifier = modifier) {
    LazyColumn(
      modifier = listModifier,
      state = state,
      contentPadding = contentPadding,
      verticalArrangement = verticalArrangement,
      content = content,
    )
    FastScroller(remember(state) { ListMetrics(state) }, contentPadding)
  }
}

/** A lazy vertical grid with a fast scroller, see [FastScrollLazyColumn]. */
@Composable
fun FastScrollLazyVerticalGrid(
  columns: GridCells,
  modifier: Modifier = Modifier,
  listModifier: Modifier = Modifier,
  state: LazyGridState = rememberLazyGridState(),
  contentPadding: PaddingValues = PaddingValues(0.dp),
  verticalArrangement: Arrangement.Vertical = Arrangement.Top,
  horizontalArrangement: Arrangement.Horizontal = Arrangement.Start,
  content: LazyGridScope.() -> Unit,
) {
  Box(modifier = modifier) {
    LazyVerticalGrid(
      modifier = listModifier,
      columns = columns,
      state = state,
      contentPadding = contentPadding,
      verticalArrangement = verticalArrangement,
      horizontalArrangement = horizontalArrangement,
      content = content,
    )
    FastScroller(remember(state) { GridMetrics(state) }, contentPadding)
  }
}

/** A lazy vertical staggered grid with a fast scroller, see [FastScrollLazyColumn]. */
@Composable
fun FastScrollLazyVerticalStaggeredGrid(
  columns: StaggeredGridCells,
  modifier: Modifier = Modifier,
  listModifier: Modifier = Modifier,
  state: LazyStaggeredGridState = rememberLazyStaggeredGridState(),
  contentPadding: PaddingValues = PaddingValues(0.dp),
  verticalItemSpacing: androidx.compose.ui.unit.Dp = 0.dp,
  horizontalArrangement: Arrangement.Horizontal = Arrangement.Start,
  content: LazyStaggeredGridScope.() -> Unit,
) {
  Box(modifier = modifier) {
    LazyVerticalStaggeredGrid(
      modifier = listModifier,
      columns = columns,
      state = state,
      contentPadding = contentPadding,
      verticalItemSpacing = verticalItemSpacing,
      horizontalArrangement = horizontalArrangement,
      content = content,
    )
    FastScroller(remember(state) { StaggeredMetrics(state) }, contentPadding)
  }
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.FastScroller(
  metrics: ScrollMetrics,
  contentPadding: PaddingValues,
) {
  val scope = rememberCoroutineScope()
  val density = LocalDensity.current
  var trackHeight by remember { mutableIntStateOf(0) }
  var dragging by remember { mutableStateOf(false) }
  val alpha = remember { Animatable(0f) }
  LaunchedEffect(metrics) {
    snapshotFlow { dragging || metrics.scrolling }
      .collectLatest { active ->
        if (active) {
          alpha.animateTo(1f, tween(FADE_MILLIS))
        } else {
          alpha.animateTo(0f, tween(FADE_MILLIS, delayMillis = HIDE_DELAY_MILLIS))
        }
      }
  }
  val thumbPx = with(density) { (ThumbLength + ThumbPadding * 2).toPx() }
  val scrollable by
    remember(metrics) {
      derivedStateOf {
        val total = metrics.total
        val visible = metrics.visible
        total > 0 && visible > 0 && visible < total && trackHeight > 0
      }
    }
  Box(
    modifier =
      Modifier.matchParentSize()
        .padding(
          top = contentPadding.calculateTopPadding(),
          bottom = contentPadding.calculateBottomPadding(),
        )
        .onSizeChanged { trackHeight = it.height }
        .graphicsLayer { this.alpha = alpha.value }
  ) {
    if (scrollable)
      Box(
        modifier =
          Modifier.align(Alignment.TopEnd)
            .testTag(FAST_SCROLL_THUMB_TAG)
            .offset {
              val range = metrics.total - metrics.visible
              val fraction =
                if (range > 0) ((metrics.first + metrics.partial) / range).coerceIn(0f, 1f) else 0f
              val travel = (trackHeight - thumbPx).coerceAtLeast(0f)
              IntOffset(0, (fraction * travel).roundToInt())
            }
            .padding(ThumbPadding)
            .width(ThumbThickness)
            .height(ThumbLength)
            .background(MaterialTheme.colorScheme.primary, RoundedCornerShape(ThumbThickness / 2))
            .pointerInput(metrics, thumbPx) {
              // The thumb's position during a drag. The layout's own is rounded to whole items,
              // which would lose the movement of a slow drag.
              var fraction = 0f
              detectVerticalDragGestures(
                onDragStart = {
                  dragging = true
                  val range = metrics.total - metrics.visible
                  fraction =
                    if (range > 0) ((metrics.first + metrics.partial) / range).coerceIn(0f, 1f)
                    else 0f
                },
                onDragEnd = { dragging = false },
                onDragCancel = { dragging = false },
              ) { change, amount ->
                change.consume()
                val travel = (trackHeight - thumbPx).coerceAtLeast(0f)
                val range = metrics.total - metrics.visible
                if (travel > 0f && range > 0) {
                  fraction = (fraction + amount / travel).coerceIn(0f, 1f)
                  val index = (fraction * range).roundToInt()
                  scope.launch { metrics.scrollTo(index) }
                }
              }
            }
      )
  }
}
