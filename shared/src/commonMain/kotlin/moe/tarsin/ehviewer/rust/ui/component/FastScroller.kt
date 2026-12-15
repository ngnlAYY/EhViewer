package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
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

/**
 * A lazy column with a fast scroller: a thumb that shows while the list scrolls or the thumb is
 * dragged, and that moves the list to the item at the thumb's position when dragged.
 */
@Composable
fun FastScrollLazyColumn(
  modifier: Modifier = Modifier,
  state: LazyListState = rememberLazyListState(),
  contentPadding: PaddingValues = PaddingValues(0.dp),
  verticalArrangement: Arrangement.Vertical = Arrangement.Top,
  content: LazyListScope.() -> Unit,
) {
  Box(modifier = modifier) {
    LazyColumn(
      state = state,
      contentPadding = contentPadding,
      verticalArrangement = verticalArrangement,
      content = content,
    )
    FastScroller(state, contentPadding)
  }
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.FastScroller(
  state: LazyListState,
  contentPadding: PaddingValues,
) {
  val scope = rememberCoroutineScope()
  val density = LocalDensity.current
  var trackHeight by remember { mutableStateOf(0) }
  var dragging by remember { mutableStateOf(false) }
  val alpha = remember { Animatable(0f) }
  LaunchedEffect(Unit) {
    snapshotFlow { dragging || state.isScrollInProgress }
      .collectLatest { active ->
        if (active) {
          alpha.animateTo(1f, tween(FADE_MILLIS))
        } else {
          alpha.animateTo(0f, tween(FADE_MILLIS, delayMillis = HIDE_DELAY_MILLIS))
        }
      }
  }
  val total = state.layoutInfo.totalItemsCount
  val visible = state.layoutInfo.visibleItemsInfo
  val scrollable = total > 0 && visible.isNotEmpty() && visible.size < total && trackHeight > 0
  val thumbPx = with(density) { (ThumbLength + ThumbPadding * 2).toPx() }
  val first = visible.firstOrNull()
  val partial = if (first != null && first.size > 0) -first.offset.toFloat() / first.size else 0f
  val fraction =
    if (scrollable) {
      ((state.firstVisibleItemIndex + partial) / (total - visible.size)).coerceIn(0f, 1f)
    } else {
      0f
    }
  val currentFraction by rememberUpdatedState(fraction)
  val travel = (trackHeight - thumbPx).coerceAtLeast(0f)
  Box(
    modifier =
      Modifier.align(Alignment.TopEnd)
        .fillMaxHeight()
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
          Modifier.testTag(FAST_SCROLL_THUMB_TAG)
            .offset { IntOffset(0, (fraction * travel).roundToInt()) }
            .padding(ThumbPadding)
            .width(ThumbThickness)
            .height(ThumbLength)
            .background(MaterialTheme.colorScheme.primary, RoundedCornerShape(ThumbThickness / 2))
            .pointerInput(total, travel) {
              detectVerticalDragGestures(
                onDragStart = { dragging = true },
                onDragEnd = { dragging = false },
                onDragCancel = { dragging = false },
              ) { change, amount ->
                change.consume()
                val target = (currentFraction + amount / travel).coerceIn(0f, 1f)
                scope.launch { state.scrollToItem((target * (total - visible.size)).roundToInt()) }
              }
            }
      )
  }
}
