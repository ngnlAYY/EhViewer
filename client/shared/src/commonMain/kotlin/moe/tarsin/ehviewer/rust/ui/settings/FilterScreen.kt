package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.NoticeDialog
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.AddFilterDialog
import uniffi.ehviewer.FilterModeEntry
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.StackEntry

/** The test tag of the add button. */
const val FILTER_ADD_TAG = "filter-add"

/** The test tag of the help button. */
const val FILTER_HELP_TAG = "filter-help"

/** The test tag of the text field of the add dialog. */
const val FILTER_TEXT_TAG = "filter-text"

/** The test tag of the mode field of the add dialog. */
const val FILTER_MODE_TAG = "filter-mode"

/** The test tag of the empty tip. */
const val FILTER_TIP_TAG = "filter-tip"

/** The test tag of the row of filter [id]. */
fun filterRowTag(id: Long): String = "filter-row-$id"

/** The test tag of the delete button of filter [id]. */
fun filterDeleteTag(id: Long): String = "filter-delete-$id"

/** The filters of the account by mode, with adding, switching and deleting. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FilterScreen(entry: StackEntry, session: ShellSession, labels: DialogLabels) {
  val view = remember(entry.id) { session.filterPage(entry.id) }
  val page = view.handle
  val snapshot = view.shown()
  val scroll = TopAppBarDefaults.pinnedScrollBehavior()
  NoticeEffect(snapshot?.notice, page::dismissNotice)
  Scaffold(
    topBar = {
      PageTopBar(
        title = entry.title,
        root = entry.root,
        session = session,
        scrollBehavior = scroll,
        actions = {
          IconButton(
            onClick = page::showHelp,
            modifier = Modifier.testTag(FILTER_HELP_TAG),
            shapes = IconButtonDefaults.shapes(),
          ) {
            Icon(EhIcons.Help, contentDescription = null)
          }
        },
      )
    },
    floatingActionButton = {
      FloatingActionButton(
        onClick = page::addTapped,
        modifier = Modifier.snackbarPadding().testTag(FILTER_ADD_TAG),
      ) {
        Icon(Icons.Default.Add, contentDescription = null)
      }
    },
  ) { padding ->
    if (snapshot?.loaded == true) {
      LazyColumn(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        contentPadding = padding,
      ) {
        snapshot.groups.forEach { group ->
          item(key = group.mode, contentType = "group") {
            Text(
              text = group.title,
              modifier =
                Modifier.padding(horizontal = 24.dp, vertical = 8.dp)
                  .animated(snapshot.animateItems, this),
              color = MaterialTheme.colorScheme.tertiary,
              style = MaterialTheme.typography.titleMedium,
            )
          }
          items(group.filters, key = { it.id }, contentType = { "filter" }) { filter ->
            Row(
              modifier =
                Modifier.fillMaxWidth()
                  .animated(snapshot.animateItems, this)
                  .clickable { page.toggle(filter.id) }
                  .testTag(filterRowTag(filter.id)),
              verticalAlignment = Alignment.CenterVertically,
            ) {
              Checkbox(checked = filter.enable, onCheckedChange = { page.toggle(filter.id) })
              Text(text = filter.text, modifier = Modifier.weight(1f))
              IconButton(
                onClick = { page.delete(filter.id) },
                modifier = Modifier.testTag(filterDeleteTag(filter.id)),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(Icons.Default.Delete, contentDescription = null)
              }
            }
          }
        }
        if (snapshot.showTip) {
          item(contentType = "tip") {
            Column(
              modifier = Modifier.padding(padding).fillMaxSize().testTag(FILTER_TIP_TAG),
              verticalArrangement = Arrangement.Center,
              horizontalAlignment = Alignment.CenterHorizontally,
            ) {
              Spacer(modifier = Modifier.size(80.dp))
              Icon(
                imageVector = EhIcons.FilterAlt,
                contentDescription = null,
                modifier = Modifier.padding(16.dp).size(120.dp),
                tint = MaterialTheme.colorScheme.primary,
              )
              Text(text = entry.title, style = MaterialTheme.typography.headlineMedium)
            }
          }
        }
      }
    }
  }
  snapshot?.add?.let { AddDialog(it, page, labels) }
  snapshot?.confirm?.let { confirm ->
    ConfirmDialog(
      message = confirm.question,
      confirmText = confirm.confirm,
      dismissText = labels.dismiss,
      onConfirm = page::confirmDelete,
      onDismiss = page::cancelDelete,
      confirmModifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
      dismissModifier = Modifier.testTag(DIALOG_OTHER_TAG),
    )
  }
  snapshot?.help?.let { help ->
    NoticeDialog(
      message = help.text,
      confirmText = labels.confirm,
      onDismiss = page::dismissHelp,
      title = help.title,
      confirmModifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
    )
  }
}

/** The modifier that animates the placement of a list item when the page animates items. */
private fun Modifier.animated(
  animate: Boolean,
  scope: androidx.compose.foundation.lazy.LazyItemScope,
): Modifier =
  if (animate)
    with(scope) {
      animateItem(fadeInSpec = tween(), placementSpec = tween(), fadeOutSpec = tween())
    }
  else this

/** What the add dialog's fields hold: the label of the chosen mode and the typed text. */
@Stable
class AddFilterForm(private val modes: List<FilterModeEntry>) {
  /** The chosen mode's label. */
  val modeField = TextFieldState(modes.first().label)

  /** The typed text. */
  val textField = TextFieldState()

  /** The chosen mode. */
  val mode: FilterModeEntry
    get() = modes.first { it.label == modeField.text.toString() }

  /** Chooses [entry]. */
  fun choose(entry: FilterModeEntry) = modeField.setTextAndPlaceCursorAtEnd(entry.label)
}

/** The add dialog: a mode and a text, sent to the page each time its button is tapped. */
@Composable
private fun AddDialog(dialog: AddFilterDialog, page: FilterPageInterface, labels: DialogLabels) {
  val form = remember { AddFilterForm(dialog.modes) }
  EhAlertDialog(
    onDismissRequest = page::dismissAdd,
    onConfirm = { page.submitAdd(form.mode.mode, form.textField.text.toString()) },
    confirmText = dialog.confirm,
    dismissText = labels.dismiss,
    title = dialog.title,
    confirmModifier = Modifier.testTag(DIALOG_CONFIRM_TAG),
    dismissModifier = Modifier.testTag(DIALOG_OTHER_TAG),
  ) {
    AddFilterBody(dialog, form)
  }
}

/** The fields of the add dialog: the mode menu and the text with the reason it was refused. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun AddFilterBody(dialog: AddFilterDialog, form: AddFilterForm) {
  var expanded by remember { mutableStateOf(false) }
  Column {
    ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = !expanded }) {
      OutlinedTextField(
        state = form.modeField,
        modifier =
          Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable)
            .testTag(FILTER_MODE_TAG),
        readOnly = true,
        label = { Text(dialog.modeLabel) },
        trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
        colors = ExposedDropdownMenuDefaults.outlinedTextFieldColors(),
      )
      ExposedDropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
        dialog.modes.forEach {
          DropdownMenuItem(
            text = { Text(it.label) },
            onClick = {
              expanded = false
              form.choose(it)
            },
            modifier = Modifier.testTag(entryTag(it.label)),
            contentPadding = ExposedDropdownMenuDefaults.ItemContentPadding,
          )
        }
      }
    }
    Spacer(modifier = Modifier.height(16.dp))
    OutlinedTextField(
      state = form.textField,
      modifier = Modifier.testTag(FILTER_TEXT_TAG),
      label = { Text(dialog.textLabel) },
      supportingText = { dialog.error?.let { Text(it) } },
      trailingIcon = {
        if (dialog.error != null) Icon(Icons.Filled.Info, contentDescription = null)
      },
      isError = dialog.error != null,
      lineLimits = TextFieldLineLimits.SingleLine,
      keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
    )
  }
}
