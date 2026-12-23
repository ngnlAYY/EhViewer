package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.ConfirmRemoveDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.LabeledCheckbox
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.rememberDialogFieldState
import uniffi.ehviewer.DownloadsDialog
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.EntrySearchInterface

/** The test tag of the confirm button of a downloads dialog. */
const val DOWNLOADS_CONFIRM_TAG = "downloads-confirm"

/** The test tag of the text field of the label name dialog. */
const val LABEL_NAME_TAG = "label-name"

/** The test tag of the box of the sort dialog that groups by label. */
const val SORT_GROUP_TAG = "sort-group"

/** The test tag of the box of the removal question that deletes the files. */
const val REMOVE_FILES_TAG = "downloads-remove-files"

/**
 * The question or the menu of the downloads screen; the answers go to [downloads], the recorded
 * search's to [bar].
 */
@Composable
internal fun DownloadsDialogs(
  dialog: DownloadsDialog,
  downloads: DownloadsScreenInterface,
  bar: EntrySearchInterface,
  labels: DialogLabels,
) {
  val dismiss = downloads::dismissDialog
  when (dialog) {
    is DownloadsDialog.Sort -> {
      var group by remember(dialog) { mutableStateOf(dialog.group) }
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = { downloads.sortPicked(it.toUInt(), group) },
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
                Modifier.clickable { downloads.statePicked(index.toUInt()) }
                  .fillMaxWidth()
                  .padding(horizontal = 8.dp)
                  .testTag(choiceTag(index)),
              verticalAlignment = Alignment.CenterVertically,
            ) {
              RadioButton(
                selected = index == dialog.selected.toInt(),
                onClick = { downloads.statePicked(index.toUInt()) },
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
        onPick = { downloads.groupingPicked(it.toUInt()) },
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is DownloadsDialog.Move ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = { downloads.moveTo(it.toUInt()) },
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is DownloadsDialog.DefaultLabel ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = dismiss,
        onPick = { downloads.defaultLabelPicked(it.toUInt()) },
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
        onConfirm = downloads::confirmRemove,
        onDismiss = dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
        filesTag = REMOVE_FILES_TAG,
      )
    is DownloadsDialog.LabelName -> LabelNameDialog(dialog, downloads, labels)
    is DownloadsDialog.DeleteLabel ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = dialog.confirmText,
        dismissText = labels.dismiss,
        onConfirm = downloads::confirmDeleteLabel,
        onDismiss = dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      )
    is DownloadsDialog.ResetProgress ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        onConfirm = downloads::confirmReset,
        onDismiss = dismiss,
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      )
    is DownloadsDialog.DeleteSearch ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = dialog.confirm,
        dismissText = labels.dismiss,
        onConfirm = { bar.answerDelete(true) },
        onDismiss = { bar.answerDelete(false) },
        confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
      )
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
@Composable
private fun LabelNameDialog(
  dialog: DownloadsDialog.LabelName,
  downloads: DownloadsScreenInterface,
  labels: DialogLabels,
) {
  val field = rememberDialogFieldState(dialog.text)
  EhAlertDialog(
    onDismissRequest = downloads::dismissDialog,
    onConfirm = { downloads.confirmLabel(field.text.toString()) },
    confirmText = labels.confirm,
    dismissText = null,
    title = dialog.title,
    confirmModifier = Modifier.testTag(DOWNLOADS_CONFIRM_TAG),
  ) {
    OutlinedTextField(
      state = field,
      modifier = Modifier.testTag(LABEL_NAME_TAG),
      label = { Text(dialog.hint) },
      trailingIcon = dialog.error?.let { { Icon(Icons.Filled.Info, contentDescription = null) } },
      supportingText = dialog.error?.let { { Text(it) } },
      isError = dialog.error != null,
    )
  }
}
