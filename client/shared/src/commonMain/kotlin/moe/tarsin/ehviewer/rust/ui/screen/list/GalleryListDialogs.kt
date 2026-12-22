package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.DateDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.SideSheetRow
import uniffi.ehviewer.GalleryListInterface
import uniffi.ehviewer.ListDialog
import uniffi.ehviewer.ToplistSheet

/** The test tag of the page dialog's text field. */
const val PAGE_FIELD_TAG = "list-page-field"

/** The test tag of the page dialog's confirm button. */
const val PAGE_CONFIRM_TAG = "list-page-confirm"

/** The test tag of the toplist choice with [keyword]. */
fun toplistTag(keyword: String): String = "toplist-$keyword"

/** The page dialog or the date dialog of the list; the input goes to [list]. */
@Composable
internal fun ListDialogs(dialog: ListDialog, list: GalleryListInterface, labels: DialogLabels) {
  when (dialog) {
    is ListDialog.Page -> {
      val input = rememberTextFieldState()
      EhAlertDialog(
        onDismissRequest = list::cancelDialog,
        onConfirm = { list.submitPage(input.text.toString()) },
        confirmText = labels.confirm,
        dismissText = null,
        title = dialog.title,
        confirmModifier = Modifier.testTag(PAGE_CONFIRM_TAG),
      ) {
        OutlinedTextField(
          state = input,
          modifier = Modifier.testTag(PAGE_FIELD_TAG),
          label = { Text(dialog.hint) },
          trailingIcon =
            dialog.error?.let { { Icon(Icons.Filled.Info, contentDescription = null) } },
          supportingText = dialog.error?.let { { Text(it) } },
          isError = dialog.error != null,
          keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
      }
    }
    is ListDialog.Date ->
      DateDialog(
        dialog.title,
        dialog.firstDay..dialog.lastDay,
        labels,
        onPick = list::pickDate,
        onCancel = list::cancelDialog,
      )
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
        SideSheetRow(
          text = choice.title,
          selected = choice.selected,
          modifier =
            Modifier.padding(horizontal = 4.dp)
              .clip(CardDefaults.shape)
              .clickable { onPick(choice.keyword) }
              .testTag(toplistTag(choice.keyword)),
        )
      }
    }
  }
}
