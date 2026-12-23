package moe.tarsin.ehviewer.rust.ui.screen.downloads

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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.DraggableRow
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.RestingElevation
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.SideSheetRow
import moe.tarsin.ehviewer.rust.ui.component.drawerTopAppBarColors
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberRowDrag
import uniffi.ehviewer.DownloadsGroupKind
import uniffi.ehviewer.DownloadsGroupRow
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSheet

const val LABEL_ADD_TAG = "label-add"

const val LABEL_DEFAULT_TAG = "label-default"

const val LABEL_GROUPING_TAG = "label-grouping"

fun groupTag(index: Int): String = "group-$index"

fun groupEditTag(index: Int): String = "group-edit-$index"

fun groupHandleTag(index: Int): String = "group-handle-$index"

/** The rows before the labels: every download and the downloads without a group. */
private const val HEADERS = 2

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun GroupSheet(
  sheet: DownloadsSheet,
  visible: Boolean,
  onDismiss: () -> Unit,
  downloads: DownloadsScreenInterface,
) {
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    TopAppBar(
      title = { Text(sheet.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
      actions = {
        if (sheet.editable) {
          IconButton(
            onClick = downloads::newLabel,
            modifier = Modifier.testTag(LABEL_ADD_TAG),
            shapes = IconButtonDefaults.shapes(),
          ) {
            Icon(EhIcons.NewLabel, contentDescription = null)
          }
          IconButton(
            onClick = downloads::chooseDefaultLabel,
            modifier = Modifier.testTag(LABEL_DEFAULT_TAG),
            shapes = IconButtonDefaults.shapes(),
          ) {
            Icon(EhIcons.Download, contentDescription = null)
          }
        }
        IconButton(
          onClick = downloads::chooseGrouping,
          modifier = Modifier.testTag(LABEL_GROUPING_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(Icons.Default.Settings, contentDescription = null)
        }
      },
      windowInsets = WindowInsets(),
      colors = drawerTopAppBarColors(),
    )
    GroupRows(sheet, onDismiss, downloads)
  }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GroupRows(
  sheet: DownloadsSheet,
  onDismiss: () -> Unit,
  downloads: DownloadsScreenInterface,
) {
  val list = rememberLazyListState()
  val drag = rememberRowDrag(list, leading = HEADERS)
  val named = sheet.rows.drop(HEADERS)
  LazyColumn(
    modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp),
    state = list,
    contentPadding = WindowInsets.systemBars.only(WindowInsetsSides.Bottom).asPaddingValues(),
  ) {
    itemsIndexed(
      sheet.rows,
      key = { index, row -> if (index < HEADERS) row.kind.name else "group:" + row.name },
      contentType = { index, _ -> if (index < HEADERS) "header" else "label" },
    ) { index, row ->
      val open = {
        when (row.kind) {
          DownloadsGroupKind.ALL -> downloads.showAll()
          DownloadsGroupKind.UNGROUPED -> downloads.showUngrouped()
          DownloadsGroupKind.NAMED -> downloads.showGroup(row.name)
        }
        onDismiss()
      }
      if (index < HEADERS) {
        GroupRow(row, index, open, Modifier, RestingElevation, null)
      } else if (!sheet.editable) {
        GroupRow(row, index, open, itemAnimation(), RestingElevation, null)
      } else {
        val label = index - HEADERS
        DraggableRow(drag, label, named.size, onSwipe = { downloads.deleteLabel(row.name) }) {
          dragged,
          elevation ->
          GroupRow(row, index, open, dragged, elevation) {
            Row {
              IconButton(
                onClick = { downloads.renameLabel(row.name) },
                modifier = Modifier.testTag(groupEditTag(index)),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(Icons.Default.Edit, contentDescription = null)
              }
              IconButton(
                onClick = {},
                modifier =
                  Modifier.testTag(groupHandleTag(index))
                    .then(
                      drag.handle(label, named.size) { from, to ->
                        downloads.moveLabel(from.toUInt(), to.toUInt())
                      }
                    ),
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
  elevation: Dp,
  trailing: (@Composable () -> Unit)?,
) {
  SideSheetRow(
    text = row.text,
    selected = row.selected,
    modifier =
      modifier.clip(CardDefaults.shape).clickable(onClick = onClick).testTag(groupTag(index)),
    shadowElevation = elevation,
    trailing = trailing,
  )
}
