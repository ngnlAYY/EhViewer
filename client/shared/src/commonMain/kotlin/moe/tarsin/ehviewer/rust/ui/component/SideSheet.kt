package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.LocalSideSheetSettled
import moe.tarsin.ehviewer.rust.ui.backProgress

private val SheetMargin = 112.dp

private val SheetMaxWidth = 360.dp

private const val SCRIM_ALPHA = 0.32f

/** How far, as a part of its width, a back gesture in progress moves the sheet toward the end. */
private const val BACK_SHIFT = 0.1f

/**
 * The speed of a drag toward the end that closes the sheet however far it went, in dp per second.
 */
private const val CLOSING_SPEED = 400f

const val SIDE_SHEET_SCRIM_TAG = "side-sheet-scrim"

const val SIDE_SHEET_TAG = "side-sheet"

/**
 * A modal sheet at the end of the window: the window less [SheetMargin] wide, at most
 * [SheetMaxWidth], with the corners at its start rounded, over a scrim that dismisses it when
 * tapped. Back dismisses it too, the sheet following a back gesture in progress, and so does a drag
 * toward the end past half its width or a quick one; a shorter drag lets it settle back. While it
 * is visible the application root's drawer takes no swipe.
 */
@Composable
fun SideSheet(
  visible: Boolean,
  onDismissRequest: () -> Unit,
  modifier: Modifier = Modifier,
  content: @Composable ColumnScope.() -> Unit,
) {
  val back = backProgress(visible, onDismissRequest)
  val settled = LocalSideSheetSettled.current
  DisposableEffect(visible, settled) {
    if (visible) settled(true)
    onDispose { if (visible) settled(false) }
  }
  BoxWithConstraints(modifier.fillMaxSize()) {
    val width = (maxWidth - SheetMargin).coerceIn(0.dp, SheetMaxWidth)
    val density = LocalDensity.current
    val widthPx = with(density) { width.toPx() }
    val closingSpeed = with(density) { CLOSING_SPEED.dp.toPx() }
    // Toward the end of the window in pixels, which is to the left in a right-to-left layout.
    val toEnd = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1 else 1
    val scope = rememberCoroutineScope()
    val dragged = remember { Animatable(0f) }
    LaunchedEffect(visible) { if (visible) dragged.snapTo(0f) }
    val drag = rememberDraggableState { delta ->
      scope.launch { dragged.snapTo((dragged.value + delta * toEnd).coerceIn(0f, widthPx)) }
    }
    AnimatedVisibility(visible = visible, enter = fadeIn(), exit = fadeOut()) {
      androidx.compose.foundation.layout.Box(
        Modifier.fillMaxSize()
          .drawBehind {
            val shown = if (widthPx > 0f) 1f - dragged.value / widthPx else 1f
            drawRect(Color.Black.copy(alpha = SCRIM_ALPHA * shown))
          }
          .clickable(
            interactionSource = remember { MutableInteractionSource() },
            indication = null,
            onClick = onDismissRequest,
          )
          .testTag(SIDE_SHEET_SCRIM_TAG)
      )
    }
    AnimatedVisibility(
      visible = visible,
      modifier = Modifier.align(Alignment.CenterEnd),
      enter = slideInHorizontally { it * toEnd },
      exit = slideOutHorizontally { it * toEnd },
    ) {
      Surface(
        modifier =
          Modifier.fillMaxHeight()
            .width(width)
            .graphicsLayer {
              translationX = (dragged.value + back.value * widthPx * BACK_SHIFT) * toEnd
            }
            .draggable(
              drag,
              Orientation.Horizontal,
              onDragStopped = { velocity ->
                val closes = dragged.value > widthPx / 2 || velocity * toEnd > closingSpeed
                if (closes) onDismissRequest() else dragged.animateTo(0f)
              },
            )
            .testTag(SIDE_SHEET_TAG),
        shape =
          MaterialTheme.shapes.large.copy(
            topEnd = CornerSize(0.dp),
            bottomEnd = CornerSize(0.dp),
          ),
        color = DrawerDefaults.modalContainerColor,
      ) {
        Column(
          Modifier.windowInsetsPadding(
            WindowInsets.systemBars.only(WindowInsetsSides.Top + WindowInsetsSides.End)
          ),
          content = content,
        )
      }
    }
  }
}

/**
 * A row of a side sheet: [text] on two lines at most, [count] after it or below it, which is never
 * cut, and [trailing] at the end.
 */
@Composable
fun SideSheetRow(
  text: String,
  selected: Boolean,
  modifier: Modifier = Modifier,
  shadowElevation: Dp = ListItemDefaults.Elevation,
  trailing: (@Composable () -> Unit)? = null,
  count: String? = null,
) {
  ListItem(
    modifier = modifier,
    shadowElevation = shadowElevation,
    headlineContent = {
      // The count takes no room from the name: where both do not fit on a line, it goes below.
      FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(text, Modifier.alignByBaseline(), maxLines = 2, overflow = TextOverflow.Ellipsis)
        count?.let { Text(it, Modifier.alignByBaseline(), maxLines = 1) }
      }
    },
    trailingContent = trailing,
    colors =
      if (selected) {
        ListItemDefaults.colors(
          containerColor = MaterialTheme.colorScheme.secondaryContainer,
          headlineColor = MaterialTheme.colorScheme.onSecondaryContainer,
          trailingIconColor = MaterialTheme.colorScheme.onSecondaryContainer,
        )
      } else {
        ListItemDefaults.colors(containerColor = DrawerDefaults.modalContainerColor)
      },
  )
}
