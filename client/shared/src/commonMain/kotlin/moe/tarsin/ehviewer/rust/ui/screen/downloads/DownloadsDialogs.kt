package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.ConfirmRemoveDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.LabeledCheckbox
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import uniffi.ehviewer.DownloadsDialog

/** The test tag of the confirm button of a downloads dialog. */
const val DOWNLOADS_CONFIRM_TAG = "downloads-confirm"

/** The test tag of the text field of the label name dialog. */
const val LABEL_NAME_TAG = "label-name"

/** The test tag of the box of the sort dialog that groups by label. */
const val SORT_GROUP_TAG = "sort-group"

/** The test tag of the box of the removal question that deletes the files. */
const val REMOVE_FILES_TAG = "downloads-remove-files"

/** The question or the menu of the downloads screen; the answers go to [surface]. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun DownloadsDialogs(
  dialog: DownloadsDialog,
  surface: DownloadsSurface,
  labels: DialogLabels,
) {
  val dismiss = surface::dismissDialog
  when (dialog) {
    is DownloadsDialog.Sort -> {
      var group by remember(dialog) { mutableStateOf(dialog.group) }
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = { surface.sortPicked(it, group) },
        rowTag = ::choiceTag,
        title = dialog.title,
        selected = dialog.selected?.toInt(),
      ) {
        LabeledCheckbox(
          checked = group,
          onCheckedChange = { group = it },
          label = dialog.groupText,
          modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp).testTag(SORT_GROUP_TAG),
        )
      }
    }
    is DownloadsDialog.State -> {
      EhDialogFrame(onDismissRequest = dismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(vertical = 8.dp)) {
          DialogTitle(dialog.title)
          dialog.rows.forEachIndexed { index, text ->
            Row(
              modifier =
                Modifier.clickable { surface.statePicked(index) }
                  .fillMaxWidth()
                  .padding(horizontal = 8.dp)
                  .testTag(choiceTag(index)),
              verticalAlignment = Alignment.CenterVertically,
            ) {
              RadioButton(
                selected = index == dialog.selected.toInt(),
                onClick = { surface.statePicked(index) },
              )
              Text(text = text)
            }
          }
        }
      }
    }
    is DownloadsDialog.Grouping ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = surface::groupingPicked,
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is DownloadsDialog.Move ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = surface::moveTo,
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is DownloadsDialog.DefaultLabel ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = surface::defaultLabelPicked,
        rowTag = ::choiceTag,
        title = dialog.title,
        selected = dialog.selected.toInt(),
      )
    is DownloadsDialog.Remove ->
      ConfirmRemoveDialog(
        key = dialog,
        title = dialog.title,
        message = dialog.message,
        filesText = dialog.filesText,
        initialFiles = dialog.files,
        labels = labels,
        onConfirm = surface::confirmRemove,
        onDismiss = dismiss,
        confirmTag = DOWNLOADS_CONFIRM_TAG,
        filesTag = REMOVE_FILES_TAG,
      )
    is DownloadsDialog.LabelName -> LabelNameDialog(dialog, surface, labels)
    is DownloadsDialog.DeleteLabel ->
      EhAlertDialog(
        onDismissRequest = dismiss,
        onConfirm = surface::confirmDeleteLabel,
        confirmText = dialog.confirmText,
        dismissText = labels.dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      ) {
        Text(dialog.message)
      }
    is DownloadsDialog.ResetProgress ->
      EhAlertDialog(
        onDismissRequest = dismiss,
        onConfirm = surface::confirmReset,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      ) {
        Text(dialog.message)
      }
    is DownloadsDialog.DeleteSearch ->
      EhAlertDialog(
        onDismissRequest = { surface.answerSearchDelete(false) },
        onConfirm = { surface.answerSearchDelete(true) },
        confirmText = dialog.confirm,
        dismissText = labels.dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      ) {
        Text(dialog.message)
      }
  }
}

@Composable
private fun DialogTitle(title: String) {
  Text(
    text = title,
    modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
    style = MaterialTheme.typography.headlineSmall,
  )
}

/** The name of a new or renamed label; the dialog stays, with the reason, while Rust rejects it. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LabelNameDialog(
  dialog: DownloadsDialog.LabelName,
  surface: DownloadsSurface,
  labels: DialogLabels,
) {
  val field = rememberTextFieldState(dialog.text)
  AlertDialog(
    onDismissRequest = surface::dismissDialog,
    confirmButton = {
      TextButton(
        onClick = { surface.confirmLabel(field.text.toString()) },
        modifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(labels.confirm)
      }
    },
    title = { Text(dialog.title) },
    text = {
      OutlinedTextField(
        state = field,
        modifier = Modifier.testTag(LABEL_NAME_TAG),
        label = { Text(dialog.hint) },
        trailingIcon = dialog.error?.let { { Icon(Icons.Filled.Info, contentDescription = null) } },
        supportingText = dialog.error?.let { { Text(it) } },
        isError = dialog.error != null,
      )
    },
  )
}
