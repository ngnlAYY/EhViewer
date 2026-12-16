package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.drawerTopAppBarColors
import uniffi.ehviewer.QuickChoice
import uniffi.ehviewer.QuickSnapshot

/** The test tag of the quick search sheet's help button. */
const val QUICK_HELP_TAG = "quick-help"

/** The test tag of the quick search sheet's add button. */
const val QUICK_ADD_TAG = "quick-add"

/** The test tag of the quick search sheet's empty tip. */
const val QUICK_TIP_TAG = "quick-tip"

/** The test tag of the quick search at [index]. */
fun quickTag(index: Int): String = "quick-$index"

/** The test tag of the drag handle of the quick search at [index]. */
fun quickHandleTag(index: Int): String = "quick-handle-$index"

/** How high a dragged row is lifted, as the shadow elevation of its card. */
private val DraggedElevation = 8.dp

/** How high a resting row is lifted. */
private val RestingElevation = 1.dp

/**
 * The side sheet of the quick searches: a bar with the help and add buttons over the saved
 * searches, which a tap opens, a swipe to the start deletes after a question and a drag on the
 * handle reorders. [firstVisible] is the index of the first gallery the list shows, which the add
 * button passes on.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun QuickSearchSheet(
  sheet: QuickSnapshot,
  visible: Boolean,
  onDismiss: () -> Unit,
  surface: ListSearchSurface,
  firstVisible: () -> Int,
) {
  LaunchedEffect(visible) { if (visible) surface.quickSheetShown() }
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    TopAppBar(
      title = { Text(sheet.title) },
      actions = {
        IconButton(
          onClick = surface::quickHelp,
          modifier = Modifier.testTag(QUICK_HELP_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(EhIcons.Help, contentDescription = sheet.helpText)
        }
        IconButton(
          onClick = { surface.quickAdd(firstVisible()) },
          modifier = Modifier.testTag(QUICK_ADD_TAG),
          shapes = IconButtonDefaults.shapes(),
          enabled = sheet.addEnabled,
        ) {
          Icon(Icons.Default.Add, contentDescription = sheet.addText)
        }
      },
      windowInsets = WindowInsets(),
      colors = drawerTopAppBarColors(),
    )
    Box(Modifier.fillMaxSize()) {
      QuickRows(
        sheet.rows,
        onTap = {
          onDismiss()
          surface.quickTapped(it)
        },
        onSwipe = surface::quickSwiped,
        onMove = surface::quickMoved,
      )
      sheet.emptyTip?.let {
        Text(it, Modifier.align(Alignment.Center).testTag(QUICK_TIP_TAG))
      }
    }
  }
}

/** The rows of the sheet; a row dragged by its handle moves by whole rows. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun QuickRows(
  rows: List<QuickChoice>,
  onTap: (Int) -> Unit,
  onSwipe: (Int) -> Unit,
  onMove: (Int, Int) -> Unit,
) {
  var dragged by remember { mutableIntStateOf(-1) }
  var dragOffset by remember { mutableFloatStateOf(0f) }
  var rowHeight by remember { mutableFloatStateOf(1f) }
  val target =
    if (dragged < 0) -1
    else (dragged + (dragOffset / rowHeight).roundToInt()).coerceIn(rows.indices)
  LazyColumn(
    modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp),
    state = rememberLazyListState(),
    contentPadding = WindowInsets.systemBars.only(WindowInsetsSides.Bottom).asPaddingValues(),
  ) {
    itemsIndexed(rows, key = { _, row -> row.id }) { index, row ->
      val shift =
        when {
          index == dragged -> dragOffset
          dragged in 0 until index && index <= target -> -rowHeight
          dragged > index && index >= target && dragged >= 0 -> rowHeight
          else -> 0f
        }
      Swipeable(onSwipe = { onSwipe(index) }) {
        val elevation by
          animateDpAsState(if (index == dragged) DraggedElevation else RestingElevation)
        ListItem(
          modifier =
            Modifier.clip(CardDefaults.shape)
              .clickable { onTap(index) }
              .onSizeChanged { rowHeight = it.height.toFloat().coerceAtLeast(1f) }
              .graphicsLayer { translationY = shift }
              .testTag(quickTag(index)),
          shadowElevation = elevation,
          headlineContent = { Text(row.name) },
          trailingContent = {
            Icon(
              EhIcons.Reorder,
              contentDescription = null,
              modifier =
                Modifier.testTag(quickHandleTag(index)).pointerInput(rows.size, index) {
                  detectDragGestures(
                    onDragStart = {
                      dragged = index
                      dragOffset = 0f
                    },
                    onDragEnd = {
                      val drop =
                        (dragged + (dragOffset / rowHeight).roundToInt()).coerceIn(rows.indices)
                      if (drop != dragged) onMove(dragged, drop)
                      dragged = -1
                    },
                    onDragCancel = { dragged = -1 },
                  ) { change, amount ->
                    change.consume()
                    dragOffset += amount.y
                  }
                },
            )
          },
          colors = ListItemDefaults.colors(containerColor = DrawerDefaults.modalContainerColor),
        )
      }
    }
  }
}

/** A row that is swiped to the start to delete it; it springs back, the question follows. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Swipeable(onSwipe: () -> Unit, content: @Composable () -> Unit) {
  val state = rememberSwipeToDismissBoxState()
  val scope = rememberCoroutineScope()
  SwipeToDismissBox(
    state = state,
    backgroundContent = {},
    enableDismissFromStartToEnd = false,
    onDismiss = { value ->
      if (value == SwipeToDismissBoxValue.EndToStart) onSwipe()
      scope.launch { state.reset() }
    },
  ) {
    content()
  }
}
