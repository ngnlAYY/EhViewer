package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.component.BackButton
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsPageInterface

/** The test tag of the menu button of a page at the bottom of the stack. */
const val PAGE_MENU_TAG = "page-menu"

/** The test tag of the back button of a page. */
const val PAGE_BACK_TAG = "page-back"

/** The test tag of a dialog's confirm button. */
const val DIALOG_CONFIRM_TAG = "dialog-confirm"

/** The test tag of a dialog's other button. */
const val DIALOG_OTHER_TAG = "dialog-other"

/** The test tag of the copy button of the sign-out dialog. */
const val DIALOG_COPY_TAG = "dialog-copy"

/** The test tag of the item [index] of a choice dialog. */
fun dialogItemTag(index: Int): String = "dialog-item-$index"

/**
 * Follows the view data of the entry [entry]: [read] gives it again after every change notice of
 * the entry, and [null] once the entry left the stack keeps the last value.
 */
@Composable
fun <T : Any> rememberSnapshot(session: ShellSession, entry: ULong, read: () -> T?): T? {
  val reader by rememberUpdatedState(read)
  var value by remember(entry) { mutableStateOf(read()) }
  LaunchedEffect(session, entry) {
    session.entryChanges(entry).collect { reader()?.let { value = it } }
  }
  return value
}

/**
 * The top bar of a page: the menu button opens the drawer on the page at the bottom of the stack,
 * every other page has a back button.
 */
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
    title = { Text(title) },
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

/** A row of a choice dialog: the chosen item is in the primary color with a check mark. */
@Composable
private fun CheckableItem(text: String, checked: Boolean, modifier: Modifier = Modifier) {
  val style = MaterialTheme.typography.titleMedium
  val primary = MaterialTheme.colorScheme.primary
  ListItem(
    headlineContent = { Text(text, style = if (checked) style.copy(color = primary) else style) },
    modifier = modifier,
    trailingContent =
      if (checked) {
        { Icon(Icons.Default.Check, contentDescription = null, tint = primary) }
      } else {
        null
      },
    colors = ListItemDefaults.colors(containerColor = Color.Transparent),
  )
}

/** The progress dialog of a step that runs, with Rust's [text]. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun BusyDialog(text: String) {
  BasicAlertDialog(
    onDismissRequest = {},
    properties = DialogProperties(dismissOnBackPress = false, dismissOnClickOutside = false),
  ) {
    Surface(
      modifier = Modifier.width(280.dp),
      shape = AlertDialogDefaults.shape,
      color = AlertDialogDefaults.containerColor,
      tonalElevation = AlertDialogDefaults.TonalElevation,
    ) {
      Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(18.dp)) {
        CircularWavyProgressIndicator(Modifier.testTag(SETTINGS_BUSY_TAG))
        Spacer(Modifier.size(18.dp))
        Text(text)
      }
    }
  }
}

/** The body of the sign-out dialog: the warning and the cookies with their copy button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SignOutBody(dialog: SettingsDialog.SignOut, page: SettingsPageInterface) {
  val cookies = rememberTextFieldState(dialog.cookies)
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

/** The dialog Rust shows on a page. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsDialogs(dialog: SettingsDialog, page: SettingsPageInterface, labels: DialogLabels) {
  when (dialog) {
    is SettingsDialog.Confirm ->
      AlertDialog(
        onDismissRequest = page::dismissDialog,
        confirmButton = {
          TextButton(
            onClick = page::confirmDialog,
            modifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(dialog.confirm)
          }
        },
        dismissButton =
          dialog.other?.let { other ->
            {
              TextButton(
                onClick = if (other.acts) page::otherDialog else page::dismissDialog,
                modifier = Modifier.testTag(DIALOG_OTHER_TAG),
                shapes = ButtonDefaults.shapes(),
              ) {
                Text(other.label ?: labels.dismiss)
              }
            }
          },
        title = dialog.title?.let { { Text(it) } },
        text =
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
      AlertDialog(
        onDismissRequest = page::dismissDialog,
        confirmButton = {
          TextButton(
            onClick = page::confirmDialog,
            modifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(dialog.confirm)
          }
        },
        dismissButton =
          dialog.clearIgneous?.let { label ->
            {
              TextButton(
                onClick = page::otherDialog,
                modifier = Modifier.testTag(DIALOG_OTHER_TAG),
                shapes = ButtonDefaults.shapes(),
              ) {
                Text(label)
              }
            }
          },
        text = { SignOutBody(dialog, page) },
        properties = DialogProperties(securePolicy = SecureFlagPolicy.SecureOn),
      )
    is SettingsDialog.Choose ->
      EhDialogFrame(onDismissRequest = page::dismissDialog) {
        Column(Modifier.padding(vertical = 8.dp)) {
          Text(
            dialog.title,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
            style = MaterialTheme.typography.headlineSmall,
          )
          FastScrollLazyColumn {
            itemsIndexed(dialog.items) { index, item ->
              CheckableItem(
                text = item,
                checked = index == dialog.selected,
                modifier =
                  Modifier.fillMaxWidth()
                    .clickable { page.pickItem(index) }
                    .padding(horizontal = 8.dp)
                    .testTag(dialogItemTag(index)),
              )
            }
          }
        }
      }
    is SettingsDialog.Time -> {
      val state = rememberTimePickerState(dialog.hour, dialog.minute)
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
