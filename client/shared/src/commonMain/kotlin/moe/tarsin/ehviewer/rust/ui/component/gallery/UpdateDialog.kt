package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import uniffi.ehviewer.UpdateDialogSnapshot

const val UPDATE_CONFIRM_TAG = "update-confirm"

const val UPDATE_CANCEL_TAG = "update-cancel"

const val UPDATE_DELETE_TAG = "update-delete"

/**
 * The update dialog of the downloads and the detail screen. The confirm button and the box that
 * deletes the earlier version show once an update is offered; [cancelText], Back and a tap outside
 * call [onDismiss].
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun UpdateDialog(
  dialog: UpdateDialogSnapshot,
  cancelText: String,
  onDelete: (Boolean) -> Unit,
  onConfirm: () -> Unit,
  onDismiss: () -> Unit,
) {
  AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text(dialog.title) },
    text = {
      // A large font or a low window leaves the message and the box less room than they need.
      Column(
        Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(16.dp),
      ) {
        VerdictLine(dialog.message, dialog.checking)
        dialog.deleteText?.let { DeleteBox(it, dialog.deleteEarlier, onDelete) }
      }
    },
    confirmButton = {
      dialog.confirmText?.let {
        TextButton(
          onClick = onConfirm,
          modifier = Modifier.testTag(UPDATE_CONFIRM_TAG),
          shapes = ButtonDefaults.shapes(),
        ) {
          Text(it)
        }
      }
    },
    dismissButton = {
      TextButton(
        onClick = onDismiss,
        modifier = Modifier.testTag(UPDATE_CANCEL_TAG),
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(cancelText)
      }
    },
  )
}

/** The box and its text as one check box. */
@Composable
private fun DeleteBox(text: String, checked: Boolean, onChange: (Boolean) -> Unit) {
  Row(
    Modifier.fillMaxWidth()
      .heightIn(min = 48.dp)
      .toggleable(value = checked, role = Role.Checkbox, onValueChange = onChange)
      .testTag(UPDATE_DELETE_TAG),
    horizontalArrangement = Arrangement.spacedBy(12.dp),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Checkbox(checked = checked, onCheckedChange = null)
    Text(text, style = MaterialTheme.typography.bodyMedium)
  }
}
