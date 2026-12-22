package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.drop
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.NoticeDialog
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.SearchDialog

/** The test tag of the page range dialog's minimum field. */
const val RANGE_FROM_TAG = "range-from"

/** The test tag of the page range dialog's maximum field. */
const val RANGE_TO_TAG = "range-to"

/** The test tag of the quick search name dialog's field. */
const val QUICK_NAME_TAG = "quick-name"

/** The test tag of the quick search name dialog's save-progress box. */
const val QUICK_PROGRESS_TAG = "quick-progress"

/** The test tag of the confirm button of a dialog of the search. */
const val SEARCH_CONFIRM_TAG = "search-confirm"

/** The test tag of the dismiss button of a dialog of the search. */
const val SEARCH_DISMISS_TAG = "search-dismiss"

private val DigitsOnly = InputTransformation {
  if (!asCharSequence().all { it.isDigit() }) revertAllChanges()
}

private fun Int.field(): String = if (this > 0) toString() else ""

/**
 * The dialog the search asks: the page range, the quick search's help, name and deletion, and the
 * recorded search's deletion.
 */
@Composable
internal fun SearchDialogs(
  dialog: SearchDialog,
  search: ListSearchInterface,
  bar: EntrySearchInterface,
  labels: DialogLabels,
) {
  when (dialog) {
    is SearchDialog.PageRange -> PageRangeDialog(dialog, search, labels)
    is SearchDialog.QuickHelp ->
      NoticeDialog(
        message = dialog.message,
        confirmText = labels.confirm,
        onDismiss = search::cancelDialog,
        title = dialog.title,
        confirmModifier = Modifier.testTag(SEARCH_CONFIRM_TAG),
        expressive = false,
      )
    is SearchDialog.QuickName -> QuickNameDialog(dialog, search, labels)
    is SearchDialog.DeleteQuick ->
      SearchQuestion(dialog.message, dialog.confirm, labels, search::answerQuickDelete)
    is SearchDialog.DeleteSearch ->
      SearchQuestion(dialog.message, dialog.confirm, labels, bar::answerDelete)
  }
}

/** A question with [confirm] and the dismiss button; [answer] gets whether it was confirmed. */
@Composable
private fun SearchQuestion(
  message: String,
  confirm: String,
  labels: DialogLabels,
  answer: (Boolean) -> Unit,
) {
  ConfirmDialog(
    message = message,
    confirmText = confirm,
    dismissText = labels.dismiss,
    onConfirm = { answer(true) },
    onDismiss = { answer(false) },
    confirmModifier = Modifier.testTag(SEARCH_CONFIRM_TAG),
    dismissModifier = Modifier.testTag(SEARCH_DISMISS_TAG),
    expressive = false,
  )
}

@Composable
private fun PageRangeDialog(
  dialog: SearchDialog.PageRange,
  search: ListSearchInterface,
  labels: DialogLabels,
) {
  val from = rememberTextFieldState(dialog.from.field())
  val to = rememberTextFieldState(dialog.to.field())
  LaunchedEffect(dialog.from) {
    if ((from.text.toString().toIntOrNull() ?: 0) != dialog.from) {
      from.setTextAndPlaceCursorAtEnd(dialog.from.field())
    }
  }
  LaunchedEffect(dialog.to) {
    if ((to.text.toString().toIntOrNull() ?: 0) != dialog.to) {
      to.setTextAndPlaceCursorAtEnd(dialog.to.field())
    }
  }
  LaunchedEffect(from, to) {
    snapshotFlow { from.text.toString() to to.text.toString() }
      .drop(1)
      .collect { (low, high) ->
        search.editPageRange(low.toIntOrNull() ?: 0, high.toIntOrNull() ?: 0)
      }
  }
  EhAlertDialog(
    onDismissRequest = search::cancelDialog,
    onConfirm = search::submitPageRange,
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = dialog.title,
    confirmModifier = Modifier.testTag(SEARCH_CONFIRM_TAG),
    dismissModifier = Modifier.testTag(SEARCH_DISMISS_TAG),
    expressive = false,
  ) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
      Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceEvenly,
      ) {
        OutlinedTextField(
          state = from,
          modifier = Modifier.width(112.dp).padding(16.dp).testTag(RANGE_FROM_TAG),
          inputTransformation = DigitsOnly,
          keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
          lineLimits = TextFieldLineLimits.SingleLine,
          isError = dialog.error != null,
        )
        Text(dialog.between)
        OutlinedTextField(
          state = to,
          modifier = Modifier.width(112.dp).padding(16.dp).testTag(RANGE_TO_TAG),
          inputTransformation = DigitsOnly,
          keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
          lineLimits = TextFieldLineLimits.SingleLine,
          isError = dialog.error != null,
        )
        Text(dialog.suffix)
      }
      dialog.error?.let { error ->
        ListItem(
          headlineContent = { Text(error, style = MaterialTheme.typography.bodySmall) },
          leadingContent = { Icon(Icons.Default.Info, contentDescription = null) },
          colors =
            ListItemDefaults.colors(
              containerColor = Color.Transparent,
              headlineColor = MaterialTheme.colorScheme.error,
              leadingIconColor = MaterialTheme.colorScheme.error,
            ),
        )
      }
    }
  }
}

@Composable
private fun QuickNameDialog(
  dialog: SearchDialog.QuickName,
  search: ListSearchInterface,
  labels: DialogLabels,
) {
  val name = rememberTextFieldState(dialog.initial)
  var progress by remember { mutableStateOf(dialog.saveProgress) }
  EhAlertDialog(
    onDismissRequest = search::cancelDialog,
    onConfirm = { search.submitQuickName(name.text.toString(), progress) },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = dialog.title,
    confirmModifier = Modifier.testTag(SEARCH_CONFIRM_TAG),
    dismissModifier = Modifier.testTag(SEARCH_DISMISS_TAG),
    expressive = false,
  ) {
    Column {
      OutlinedTextField(
        state = name,
        modifier = Modifier.fillMaxWidth().testTag(QUICK_NAME_TAG),
        label = { Text(dialog.hint) },
        lineLimits = TextFieldLineLimits.SingleLine,
        isError = dialog.error != null,
        trailingIcon =
          dialog.error?.let { { Icon(Icons.Default.Info, contentDescription = null) } },
        supportingText = dialog.error?.let { { Text(it) } },
      )
      Row(
        modifier =
          Modifier.fillMaxWidth()
            .toggleable(value = progress, role = Role.Checkbox, onValueChange = { progress = it })
            .padding(top = 8.dp)
            .testTag(QUICK_PROGRESS_TAG),
        verticalAlignment = Alignment.CenterVertically,
      ) {
        Checkbox(checked = progress, onCheckedChange = null)
        Text(dialog.saveProgressText, modifier = Modifier.padding(start = 8.dp))
      }
    }
  }
}
