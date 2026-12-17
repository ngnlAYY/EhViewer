package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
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
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemColors
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.Swipeable
import moe.tarsin.ehviewer.rust.ui.component.draggedItemAnimation
import moe.tarsin.ehviewer.rust.ui.component.drawerTopAppBarColors
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberRowDrag
import uniffi.ehviewer.DownloadsGroupKind
import uniffi.ehviewer.DownloadsGroupRow
import uniffi.ehviewer.DownloadsSheet

/** The test tag of the sheet's button that adds a label. */
const val LABEL_ADD_TAG = "label-add"

/** The test tag of the sheet's button for the label new downloads use. */
const val LABEL_DEFAULT_TAG = "label-default"

/** The test tag of the sheet's button for the grouping. */
const val LABEL_GROUPING_TAG = "label-grouping"

/** The test tag of the row [index] of the sheet. */
fun groupTag(index: Int): String = "group-$index"

/** The test tag of the button that renames the label at [index] of the sheet. */
fun groupEditTag(index: Int): String = "group-edit-$index"

/** The test tag of the drag handle of the label at [index] of the sheet. */
fun groupHandleTag(index: Int): String = "group-handle-$index"

/** How high a dragged row is lifted, as the shadow elevation of its card. */
private val DraggedElevation = 8.dp

/** How high a resting row is lifted. */
private val RestingElevation = 1.dp

/** The rows before the labels: every download and the downloads without a group. */
private const val HEADERS = 2

@Composable
private fun rowColors(selected: Boolean): ListItemColors =
  if (selected) {
    ListItemDefaults.colors(
      containerColor = MaterialTheme.colorScheme.secondaryContainer,
      headlineColor = MaterialTheme.colorScheme.onSecondaryContainer,
      trailingIconColor = MaterialTheme.colorScheme.onSecondaryContainer,
    )
  } else {
    ListItemDefaults.colors(containerColor = DrawerDefaults.modalContainerColor)
  }

/**
 * The side sheet of the groups: a bar with the buttons that add a label, choose the default label
 * and choose the grouping, over a row for every download, one for the downloads without a group and
 * one for each label or artist. A label has buttons to rename it and to drag it, and a swipe to the
 * start deletes it after a question.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun GroupSheet(
  sheet: DownloadsSheet,
  visible: Boolean,
  onDismiss: () -> Unit,
  surface: DownloadsSurface,
) {
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    TopAppBar(
      title = { Text(sheet.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
      actions = {
        if (sheet.editable) {
          IconButton(
            onClick = surface::newLabel,
            modifier = Modifier.testTag(LABEL_ADD_TAG),
            shapes = IconButtonDefaults.shapes(),
          ) {
            Icon(EhIcons.NewLabel, contentDescription = null)
          }
          IconButton(
            onClick = surface::chooseDefaultLabel,
            modifier = Modifier.testTag(LABEL_DEFAULT_TAG),
            shapes = IconButtonDefaults.shapes(),
          ) {
            Icon(EhIcons.Download, contentDescription = null)
          }
        }
        IconButton(
          onClick = surface::chooseGrouping,
          modifier = Modifier.testTag(LABEL_GROUPING_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(Icons.Default.Settings, contentDescription = null)
        }
      },
      windowInsets = WindowInsets(),
      colors = drawerTopAppBarColors(),
    )
    GroupRows(sheet, onDismiss, surface)
  }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GroupRows(sheet: DownloadsSheet, onDismiss: () -> Unit, surface: DownloadsSurface) {
  val drag = rememberRowDrag()
  val named = sheet.rows.drop(HEADERS)
  LazyColumn(
    modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp),
    state = rememberLazyListState(),
    contentPadding = WindowInsets.systemBars.only(WindowInsetsSides.Bottom).asPaddingValues(),
  ) {
    itemsIndexed(
      sheet.rows,
      key = { index, row -> if (index < HEADERS) row.kind.name else "group:" + row.name },
    ) { index, row ->
      val open = {
        when (row.kind) {
          DownloadsGroupKind.ALL -> surface.showAll()
          DownloadsGroupKind.UNGROUPED -> surface.showUngrouped()
          DownloadsGroupKind.NAMED -> surface.showGroup(row.name)
        }
        onDismiss()
      }
      if (index < HEADERS) {
        GroupRow(row, index, open, Modifier, RestingElevation, null)
      } else if (!sheet.editable) {
        GroupRow(row, index, open, itemAnimation(), RestingElevation, null)
      } else {
        val label = index - HEADERS
        Swipeable(onSwipe = { surface.deleteLabel(row.name) }, modifier = draggedItemAnimation()) {
          val elevation by
            animateDpAsState(if (label == drag.dragged) DraggedElevation else RestingElevation)
          GroupRow(
            row,
            index,
            open,
            Modifier.onSizeChanged { drag.rowHeight = it.height.toFloat().coerceAtLeast(1f) }
              .graphicsLayer { translationY = drag.shift(label, named.size) },
            elevation,
          ) {
            Row {
              IconButton(
                onClick = { surface.renameLabel(row.name) },
                modifier = Modifier.testTag(groupEditTag(index)),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(Icons.Default.Edit, contentDescription = null)
              }
              IconButton(
                onClick = {},
                modifier =
                  Modifier.testTag(groupHandleTag(index))
                    .then(drag.handle(label, named.size, surface::moveLabel)),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(EhIcons.Reorder, contentDescription = null)
              }
            }
          }
        }
      }
    }
  }
}

@Composable
private fun GroupRow(
  row: DownloadsGroupRow,
  index: Int,
  onClick: () -> Unit,
  modifier: Modifier,
  elevation: androidx.compose.ui.unit.Dp,
  trailing: (@Composable () -> Unit)?,
) {
  ListItem(
    modifier =
      modifier.clip(CardDefaults.shape).clickable(onClick = onClick).testTag(groupTag(index)),
    shadowElevation = elevation,
    headlineContent = { Text(row.text) },
    trailingContent = trailing,
    colors = rowColors(row.selected),
  )
}
