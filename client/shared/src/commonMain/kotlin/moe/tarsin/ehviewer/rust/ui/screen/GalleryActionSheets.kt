package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import moe.tarsin.ehviewer.rust.ui.component.CheckableItem
import moe.tarsin.ehviewer.rust.ui.component.CircularLayout
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.LabeledCheckbox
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

/** The question or the menu of the long-pressed gallery; the answers go to [surface]. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ActionSheetDialog(
  sheet: ActionSheet,
  surface: GalleryActionsSurface,
  labels: DialogLabels,
) {
  when (sheet) {
    is ActionSheet.Menu -> ActionMenu(sheet, surface)
    is ActionSheet.DownloadLabel -> DownloadLabelDialog(sheet, surface)
    is ActionSheet.MoveLabel ->
      LabelChoices(sheet.title, sheet.rows, surface::dismissSheet, surface::pickMoveLabel) {}
    is ActionSheet.FavoriteSlot ->
      FavoriteSlotDialog(sheet, surface::pickFavoriteSlot, surface::dismissSheet)
    is ActionSheet.ConfirmRemove ->
      ConfirmRemoveDialog(sheet, labels, surface::confirmRemove, surface::dismissSheet)
  }
}

/** The question of the label of new downloads, with the box that keeps the pick as the default. */
@Composable
internal fun DownloadLabelDialog(sheet: ActionSheet.DownloadLabel, surface: DownloadLabelSurface) {
  var remembered by remember(sheet) { mutableStateOf(false) }
  LabelChoices(
    sheet.title,
    sheet.rows,
    surface::dismissSheet,
    { surface.pickDownloadLabel(it, remembered) },
  ) {
    LabeledCheckbox(
      checked = remembered,
      onCheckedChange = { remembered = it },
      label = sheet.rememberText,
      modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp).testTag(REMEMBER_TAG),
    )
  }
}

/** The question of removing a download; [onConfirm] says whether its files go too. */
@Composable
internal fun ConfirmRemoveDialog(
  sheet: ActionSheet.ConfirmRemove,
  labels: DialogLabels,
  onConfirm: (Boolean) -> Unit,
  onDismiss: () -> Unit,
) {
  var files by remember(sheet) { mutableStateOf(sheet.files) }
  EhAlertDialog(
    onDismissRequest = onDismiss,
    onConfirm = { onConfirm(files) },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = sheet.title,
    confirmModifier = Modifier.testTag(REMOVE_CONFIRM_TAG),
  ) {
    Column {
      Text(sheet.message, style = MaterialTheme.typography.titleMedium)
      Spacer(Modifier.height(16.dp))
      LabeledCheckbox(
        checked = files,
        onCheckedChange = { files = it },
        label = sheet.filesText,
        modifier = Modifier.fillMaxWidth().testTag(FILES_TAG),
        indication = null,
      )
    }
  }
}

/** The menu of the actions of a gallery: its title over a row for each action. */
@Composable
private fun ActionMenu(sheet: ActionSheet.Menu, surface: GalleryActionsSurface) {
  EhDialogFrame(onDismissRequest = surface::dismissSheet) {
    LazyColumn {
      stickyHeader {
        Text(
          sheet.title,
          Modifier.padding(horizontal = 16.dp).padding(top = 16.dp),
          style = MaterialTheme.typography.titleMedium,
        )
      }
      itemsIndexed(sheet.rows) { _, row ->
        ListItem(
          headlineContent = { Text(row.label, style = MaterialTheme.typography.titleMedium) },
          modifier =
            Modifier.clickable { surface.pickAction(row.action) }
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

/** A dialog of a [title] over the [labels] to pick and a [footer] under them. */
@Composable
internal fun LabelChoices(
  title: String,
  labels: List<String>,
  onDismiss: () -> Unit,
  onPick: (Int) -> Unit,
  footer: @Composable () -> Unit,
) {
  EhDialogFrame(onDismissRequest = onDismiss) {
    Column(Modifier.padding(vertical = 8.dp)) {
      Text(
        title,
        Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        style = MaterialTheme.typography.headlineSmall,
      )
      FastScrollLazyColumn {
        itemsIndexed(labels) { index, label ->
          CheckableItem(
            text = label,
            checked = false,
            modifier =
              Modifier.fillMaxWidth()
                .clickable { onPick(index) }
                .padding(horizontal = 8.dp)
                .testTag(choiceTag(index)),
          )
        }
      }
      footer()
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
