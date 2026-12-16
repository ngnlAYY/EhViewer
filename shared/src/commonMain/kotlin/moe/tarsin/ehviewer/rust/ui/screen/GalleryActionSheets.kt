package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.GalleryAction

/** The test tag of the row of [action] in the action menu. */
fun actionTag(action: GalleryAction): String = "action-" + action.name

/** The test tag of the row [index] of a question's list. */
fun choiceTag(index: Int): String = "choice-$index"

/** The test tag of the confirm button of the removal question. */
const val REMOVE_CONFIRM_TAG = "remove-confirm"

/** The test tag of the note field of the favorite question. */
const val NOTE_FIELD_TAG = "favorite-note"

/** The test tag of the box that remembers a label. */
const val REMEMBER_TAG = "label-remember"

/** The test tag of the box that deletes the files with a download. */
const val FILES_TAG = "remove-files"

private fun GalleryAction.icon(): ImageVector =
  when (this) {
    GalleryAction.READ -> EhIcons.MenuBook
    GalleryAction.DOWNLOAD -> EhIcons.Download
    GalleryAction.DELETE_DOWNLOAD -> Icons.Default.Delete
    GalleryAction.FAVORITE -> Icons.Default.Favorite
    GalleryAction.UNFAVORITE -> EhIcons.HeartBroken
    GalleryAction.MOVE -> EhIcons.DriveFileMove
  }

/** The question or the menu of the long-pressed gallery; the answers go to [surface]. */
@Composable
internal fun ActionSheetDialog(
  sheet: ActionSheet,
  surface: GalleryListSurface,
  labels: DialogLabels,
) {
  when (sheet) {
    is ActionSheet.Menu ->
      EhDialogFrame(onDismissRequest = surface::dismissSheet) {
        Column(Modifier.padding(vertical = 24.dp)) {
          Text(
            sheet.title,
            Modifier.padding(horizontal = 24.dp),
            style = MaterialTheme.typography.headlineSmall,
            maxLines = 2,
          )
          Column(Modifier.padding(top = 16.dp).verticalScroll(rememberScrollState())) {
            for (row in sheet.rows) {
              Row(
                Modifier.fillMaxWidth()
                  .clickable { surface.pickAction(row.action) }
                  .padding(horizontal = 24.dp, vertical = 12.dp)
                  .testTag(actionTag(row.action)),
                verticalAlignment = Alignment.CenterVertically,
              ) {
                Icon(row.action.icon(), contentDescription = null, Modifier.size(24.dp))
                Text(row.label, Modifier.padding(start = 16.dp))
              }
            }
          }
        }
      }
    is ActionSheet.DownloadLabel -> {
      var remembered by remember(sheet) { mutableStateOf(false) }
      Rows(
        sheet.title,
        sheet.rows,
        surface::dismissSheet,
        footer = {
          Row(
            Modifier.fillMaxWidth()
              .clickable { remembered = !remembered }
              .padding(horizontal = 16.dp)
              .testTag(REMEMBER_TAG),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Checkbox(
              checked = remembered,
              onCheckedChange = null,
              modifier = Modifier.padding(8.dp),
            )
            Text(sheet.rememberText)
          }
        },
      ) {
        surface.pickDownloadLabel(it, remembered)
      }
    }
    is ActionSheet.MoveLabel ->
      Rows(sheet.title, sheet.rows, surface::dismissSheet, footer = {}) {
        surface.pickMoveLabel(it)
      }
    is ActionSheet.FavoriteSlot -> {
      var note by remember(sheet) { mutableStateOf(sheet.note) }
      EhDialogFrame(onDismissRequest = surface::dismissSheet) {
        Column(Modifier.padding(vertical = 24.dp)) {
          Text(
            sheet.title,
            Modifier.padding(horizontal = 24.dp),
            style = MaterialTheme.typography.headlineSmall,
          )
          Column(Modifier.padding(top = 16.dp).verticalScroll(rememberScrollState())) {
            sheet.rows.forEachIndexed { index, row ->
              Row(
                Modifier.fillMaxWidth()
                  .clickable { surface.pickFavoriteSlot(index, note) }
                  .padding(horizontal = 24.dp, vertical = 4.dp)
                  .testTag(choiceTag(index)),
                verticalAlignment = Alignment.CenterVertically,
              ) {
                RadioButton(selected = row.selected, onClick = null)
                Text(row.label, Modifier.padding(start = 16.dp))
              }
            }
          }
          OutlinedTextField(
            value = note,
            onValueChange = { note = it.take(sheet.noteLimit.toInt()) },
            modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp).testTag(NOTE_FIELD_TAG),
            label = { Text(sheet.noteHint) },
            singleLine = true,
          )
        }
      }
    }
    is ActionSheet.ConfirmRemove -> {
      var files by remember(sheet) { mutableStateOf(sheet.files) }
      EhAlertDialog(
        onDismissRequest = surface::dismissSheet,
        onConfirm = { surface.confirmRemove(files) },
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
      ) {
        Column {
          Text(sheet.message)
          Row(
            Modifier.fillMaxWidth().clickable { files = !files }.testTag(FILES_TAG),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Checkbox(checked = files, onCheckedChange = null, modifier = Modifier.padding(8.dp))
            Text(sheet.filesText)
          }
        }
      }
    }
  }
}

/** A dialog of a title over rows to pick and a [footer]. */
@Composable
private fun Rows(
  title: String,
  rows: List<String>,
  onDismiss: () -> Unit,
  footer: @Composable () -> Unit,
  onPick: (Int) -> Unit,
) {
  EhDialogFrame(onDismissRequest = onDismiss) {
    Column(Modifier.padding(vertical = 24.dp)) {
      Text(
        title,
        Modifier.padding(horizontal = 24.dp),
        style = MaterialTheme.typography.headlineSmall,
      )
      Column(Modifier.padding(top = 16.dp).verticalScroll(rememberScrollState())) {
        rows.forEachIndexed { index, row ->
          Text(
            row,
            Modifier.fillMaxWidth()
              .clickable { onPick(index) }
              .padding(horizontal = 24.dp, vertical = 12.dp)
              .testTag(choiceTag(index)),
          )
        }
      }
      footer()
    }
  }
}
