package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import uniffi.ehviewer.ListDialog
import uniffi.ehviewer.ToplistSheet

/** The test tag of the page dialog's text field. */
const val PAGE_FIELD_TAG = "list-page-field"

/** The test tag of the date dialog's confirm button. */
const val DATE_CONFIRM_TAG = "list-date-confirm"

/** The test tag of the toplist choice with [keyword]. */
fun toplistTag(keyword: String): String = "toplist-$keyword"

/** The page dialog or the date dialog of the list; the input goes to [surface]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ListDialogs(dialog: ListDialog, surface: GalleryListSurface, labels: DialogLabels) {
  when (dialog) {
    is ListDialog.Page -> {
      var input by remember(dialog) { mutableStateOf("") }
      EhDialogFrame(onDismissRequest = surface::cancelDialog, respectDefaultWidth = false) {
        Column(Modifier.padding(24.dp)) {
          Text(dialog.title, style = MaterialTheme.typography.headlineSmall)
          OutlinedTextField(
            value = input,
            onValueChange = { input = it },
            modifier = Modifier.padding(top = 16.dp).testTag(PAGE_FIELD_TAG),
            label = { Text(dialog.hint) },
            trailingIcon =
              dialog.error?.let { { Icon(Icons.Filled.Info, contentDescription = null) } },
            isError = dialog.error != null,
            supportingText = dialog.error?.let { { Text(it) } },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
          )
          TextButton(
            onClick = { surface.submitPage(input) },
            modifier = Modifier.align(Alignment.End).padding(top = 24.dp),
          ) {
            Text(labels.confirm)
          }
        }
      }
    }
    is ListDialog.Date -> {
      val state = rememberDatePickerState()
      DatePickerDialog(
        onDismissRequest = surface::cancelDialog,
        confirmButton = {
          TextButton(
            onClick = {
              state.selectedDateMillis?.let { surface.pickDate(isoDate(it)) }
                ?: surface.cancelDialog()
            },
            modifier = Modifier.testTag(DATE_CONFIRM_TAG),
          ) {
            Text(labels.confirm)
          }
        },
        dismissButton = { TextButton(onClick = surface::cancelDialog) { Text(labels.dismiss) } },
      ) {
        DatePicker(
          state = state,
          title = {
            Text(dialog.title, Modifier.padding(start = 24.dp, end = 12.dp, top = 16.dp))
          },
        )
      }
    }
  }
}

/** The side sheet that picks the toplist; [visible] is the sheet's own state. */
@Composable
internal fun ToplistSideSheet(
  sheet: ToplistSheet,
  visible: Boolean,
  onDismiss: () -> Unit,
  onPick: (String) -> Unit,
) {
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    EhDrawerTopAppBar(sheet.title)
    Column(Modifier.verticalScroll(rememberScrollState())) {
      for (choice in sheet.choices) {
        ListItem(
          headlineContent = { Text(choice.title) },
          modifier =
            Modifier.padding(horizontal = 4.dp)
              .clip(CardDefaults.shape)
              .clickable { onPick(choice.keyword) }
              .testTag(toplistTag(choice.keyword)),
          colors =
            if (choice.selected) {
              ListItemDefaults.colors(
                containerColor = MaterialTheme.colorScheme.secondaryContainer,
                headlineColor = MaterialTheme.colorScheme.onSecondaryContainer,
              )
            } else {
              ListItemDefaults.colors(containerColor = DrawerDefaults.modalContainerColor)
            },
        )
      }
    }
  }
}
