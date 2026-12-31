package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.component.BackButton
import moe.tarsin.ehviewer.rust.ui.component.BarTitle
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.processToken
import moe.tarsin.ehviewer.rust.ui.rememberDialogFieldState
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsPageInterface

const val PAGE_MENU_TAG = "page-menu"

const val PAGE_BACK_TAG = "page-back"

const val DIALOG_CONFIRM_TAG = "dialog-confirm"

const val DIALOG_OTHER_TAG = "dialog-other"

const val DIALOG_COPY_TAG = "dialog-copy"

fun dialogItemTag(index: Int): String = "dialog-item-$index"

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PageTopBar(
  title: String,
  root: Boolean,
  session: ShellSession,
  scrollBehavior: TopAppBarScrollBehavior? = null,
  actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
) {
  TopAppBar(
    title = { BarTitle(title) },
    navigationIcon = {
      if (root) {
        IconButton(
          onClick = { session.drawerSettled(true) },
          modifier = Modifier.testTag(PAGE_MENU_TAG),
        ) {
          Icon(Icons.Default.Menu, contentDescription = null)
        }
      } else {
        Row(Modifier.testTag(PAGE_BACK_TAG)) { BackButton(onClick = { session.back() }) }
      }
    },
    actions = actions,
    scrollBehavior = scrollBehavior,
  )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SignOutBody(dialog: SettingsDialog.SignOut, page: SettingsPageInterface) {
  val cookies = rememberDialogFieldState(dialog.cookies)
  Column {
    Text(dialog.warning.toAnnotated())
    Spacer(Modifier.height(16.dp))
    OutlinedTextField(
      state = cookies,
      readOnly = true,
      trailingIcon = {
        IconButton(
          onClick = page::copyCookies,
          modifier = Modifier.testTag(DIALOG_COPY_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(EhIcons.ContentCopy, contentDescription = null)
        }
      },
    )
  }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsDialogs(dialog: SettingsDialog, page: SettingsPageInterface, labels: DialogLabels) {
  when (dialog) {
    is SettingsDialog.Confirm ->
      EhAlertDialog(
        onDismissRequest = page::dismissDialog,
        onConfirm = page::confirmDialog,
        confirmText = dialog.confirm,
        dismissText = dialog.other?.let { it.label ?: labels.dismiss },
        title = dialog.title,
        confirmModifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
        dismissModifier = Modifier.testTag(DIALOG_OTHER_TAG),
        onDismiss = if (dialog.other?.acts == true) page::otherDialog else page::dismissDialog,
        content =
          if (dialog.heading == null && dialog.text.isEmpty()) {
            null
          } else {
            {
              Column(Modifier.verticalScroll(rememberScrollState())) {
                dialog.heading?.let {
                  Text(it, style = MaterialTheme.typography.headlineSmall)
                  Spacer(Modifier.height(16.dp))
                }
                if (dialog.text.isNotEmpty()) Text(dialog.text)
              }
            }
          },
      )
    is SettingsDialog.SignOut ->
      EhAlertDialog(
        onDismissRequest = page::dismissDialog,
        onConfirm = page::confirmDialog,
        confirmText = dialog.confirm,
        dismissText = dialog.clearIgneous,
        confirmModifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
        dismissModifier = Modifier.testTag(DIALOG_OTHER_TAG),
        onDismiss = page::otherDialog,
        properties = DialogProperties(securePolicy = SecureFlagPolicy.SecureOn),
      ) {
        SignOutBody(dialog, page)
      }
    is SettingsDialog.Choose ->
      SelectItemDialog(
        rows = dialog.items,
        onDismissRequest = page::dismissDialog,
        onPick = page::pickItem,
        rowTag = ::dialogItemTag,
        title = dialog.title,
        selected = dialog.selected,
      )
    is SettingsDialog.Time -> {
      // A time an earlier process saved would turn up instead of the dialog's.
      val state = key(processToken) { rememberTimePickerState(dialog.hour, dialog.minute) }
      TimePickerDialog(
        onDismissRequest = page::dismissDialog,
        confirmButton = {
          TextButton(
            onClick = { page.pickTime(state.hour, state.minute) },
            modifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(labels.confirm)
          }
        },
        title = {
          Text(
            modifier = Modifier.fillMaxWidth().padding(bottom = 20.dp),
            text = dialog.title,
            style = MaterialTheme.typography.labelMedium,
          )
        },
        dismissButton = {
          TextButton(
            onClick = page::dismissDialog,
            modifier = Modifier.testTag(DIALOG_OTHER_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(labels.dismiss)
          }
        },
      ) {
        TimePicker(state = state)
      }
    }
  }
}
