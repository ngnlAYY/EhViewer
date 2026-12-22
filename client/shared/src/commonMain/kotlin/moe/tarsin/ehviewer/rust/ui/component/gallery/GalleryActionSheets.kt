package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ShapeDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.CircularLayout
import moe.tarsin.ehviewer.rust.ui.component.ConfirmRemoveDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.LabeledCheckbox
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.EntryActionsInterface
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

/** The corner of a favorite choice's ripple. */
private val ChoiceCorner = RoundedCornerShape(8.dp)

/** The share of the circle's width a favorite choice takes. */
private const val CHOICE_WIDTH = 0.2f

/** The share of the circle's width the note field takes. */
private const val NOTE_WIDTH = 0.45f

private fun GalleryAction.icon(): ImageVector =
  when (this) {
    GalleryAction.READ -> EhIcons.MenuBook
    GalleryAction.DOWNLOAD -> EhIcons.Download
    GalleryAction.DELETE_DOWNLOAD -> Icons.Default.Delete
    GalleryAction.FAVORITE -> Icons.Default.Favorite
    GalleryAction.UNFAVORITE -> EhIcons.HeartBroken
    GalleryAction.MOVE -> EhIcons.DriveFileMove
  }

/** The question or the menu of the long-pressed gallery; the answers go to [actions]. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ActionSheetDialog(
  sheet: ActionSheet,
  actions: EntryActionsInterface,
  labels: DialogLabels,
) {
  when (sheet) {
    is ActionSheet.Menu -> ActionMenu(sheet, actions)
    is ActionSheet.DownloadLabel -> DownloadLabelDialog(sheet, actions)
    is ActionSheet.MoveLabel ->
      SelectItemDialog(
        rows = sheet.rows,
        onDismissRequest = actions::dismiss,
        onPick = { actions.pickMoveLabel(it.toUInt()) },
        rowTag = ::choiceTag,
        title = sheet.title,
      )
    is ActionSheet.FavoriteSlot,
    is ActionSheet.ConfirmRemove ->
      SlotSheetDialog(
        sheet,
        labels,
        onPickSlot = { row, note -> actions.pickFavoriteSlot(row.toUInt(), note) },
        onConfirmRemove = actions::confirmRemove,
        onDismiss = actions::dismiss,
      )
  }
}

/**
 * The favorite question or the removal question of one gallery, for the lists and its details;
 * [sheet] of another kind shows nothing.
 */
@Composable
internal fun SlotSheetDialog(
  sheet: ActionSheet,
  labels: DialogLabels,
  onPickSlot: (Int, String) -> Unit,
  onConfirmRemove: (Boolean) -> Unit,
  onDismiss: () -> Unit,
) {
  when (sheet) {
    is ActionSheet.FavoriteSlot -> FavoriteSlotDialog(sheet, onPickSlot, onDismiss)
    is ActionSheet.ConfirmRemove ->
      ConfirmRemoveDialog(
        key = sheet,
        title = sheet.title,
        message = sheet.message,
        filesText = sheet.filesText,
        initialFiles = sheet.files,
        labels = labels,
        onConfirm = onConfirmRemove,
        onDismiss = onDismiss,
        confirmTag = REMOVE_CONFIRM_TAG,
        filesTag = FILES_TAG,
      )
    else -> Unit
  }
}

/** The question of the label of new downloads, with the box that keeps the pick as the default. */
@Composable
internal fun DownloadLabelDialog(
  sheet: ActionSheet.DownloadLabel,
  actions: EntryActionsInterface,
) {
  var remembered by remember(sheet) { mutableStateOf(false) }
  SelectItemDialog(
    rows = sheet.rows,
    onDismissRequest = actions::dismiss,
    onPick = { actions.pickDownloadLabel(it.toUInt(), remembered) },
    rowTag = ::choiceTag,
    title = sheet.title,
  ) {
    LabeledCheckbox(
      checked = remembered,
      onCheckedChange = { remembered = it },
      label = sheet.rememberText,
      modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp).testTag(REMEMBER_TAG),
    )
  }
}

/** The menu of the actions of a gallery: its title over a row for each action. */
@Composable
private fun ActionMenu(sheet: ActionSheet.Menu, actions: EntryActionsInterface) {
  EhDialogFrame(onDismissRequest = actions::dismiss) {
    LazyColumn {
      stickyHeader {
        Text(
          sheet.title,
          Modifier.padding(horizontal = 16.dp).padding(top = 16.dp),
          style = MaterialTheme.typography.titleMedium,
        )
      }
      itemsIndexed(sheet.rows, contentType = { _, _ -> "action" }) { _, row ->
        ListItem(
          headlineContent = { Text(row.label, style = MaterialTheme.typography.titleMedium) },
          modifier =
            Modifier.clickable { actions.pick(row.action) }
              .padding(horizontal = 8.dp)
              .testTag(actionTag(row.action)),
          leadingContent = {
            Icon(
              row.action.icon(),
              contentDescription = null,
              tint = AlertDialogDefaults.iconContentColor,
            )
          },
          colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        )
      }
    }
  }
}

/** The icon of a row of the favorite question. */
private fun favoriteIcon(removal: Boolean, selected: Boolean): ImageVector =
  when {
    removal -> EhIcons.HeartBroken
    selected -> Icons.Default.Favorite
    else -> Icons.Default.FavoriteBorder
  }

/**
 * The question where to put the favorite: the note field in the middle of a circle of the places,
 * each with its icon and name; [onPick] gets the place's row and the note.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun FavoriteSlotDialog(
  sheet: ActionSheet.FavoriteSlot,
  onPick: (Int, String) -> Unit,
  onDismiss: () -> Unit,
) {
  EhDialogFrame(onDismissRequest = onDismiss, respectDefaultWidth = false) {
    Column {
      Text(
        sheet.title,
        Modifier.padding(horizontal = 16.dp).padding(top = 16.dp),
        style = MaterialTheme.typography.titleMedium,
      )
      CircularLayout(Modifier.fillMaxWidth().aspectRatio(1f)) {
        val note = rememberTextFieldState(sheet.note)
        TextField(
          state = note,
          modifier = Modifier.fillMaxWidth(NOTE_WIDTH).aspectRatio(1f).testTag(NOTE_FIELD_TAG),
          label = { Text(sheet.noteHint) },
          trailingIcon = {
            if (note.text.isNotEmpty()) {
              IconButton(onClick = { note.clearText() }, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Default.Close, contentDescription = null)
              }
            }
          },
          supportingText = {
            Text(
              "${note.text.toString().encodeToByteArray().size} / ${sheet.noteLimit}",
              Modifier.fillMaxWidth(),
              textAlign = TextAlign.End,
            )
          },
          shape = ShapeDefaults.ExtraSmall,
          colors =
            TextFieldDefaults.colors(
              focusedIndicatorColor = Color.Transparent,
              unfocusedIndicatorColor = Color.Transparent,
            ),
        )
        sheet.rows.forEachIndexed { index, row ->
          Column(
            Modifier.clip(ChoiceCorner)
              .clickable { onPick(index, note.text.toString()) }
              .fillMaxWidth(CHOICE_WIDTH)
              .testTag(choiceTag(index)),
            horizontalAlignment = Alignment.CenterHorizontally,
          ) {
            Icon(
              favoriteIcon(sheet.removal && index == 0, row.selected),
              contentDescription = null,
              tint = AlertDialogDefaults.iconContentColor,
            )
            Text(
              row.label,
              textAlign = TextAlign.Center,
              overflow = TextOverflow.Ellipsis,
              maxLines = 2,
              style = MaterialTheme.typography.bodySmall,
            )
          }
        }
      }
    }
  }
}
