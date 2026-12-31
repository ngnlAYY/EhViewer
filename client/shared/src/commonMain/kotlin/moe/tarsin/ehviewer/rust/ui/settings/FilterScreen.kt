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
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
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
import moe.tarsin.ehviewer.rust.ui.component.LocalAnimateItems
import moe.tarsin.ehviewer.rust.ui.component.NoticeDialog
import moe.tarsin.ehviewer.rust.ui.processToken
import moe.tarsin.ehviewer.rust.ui.rememberDialogFieldState
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.AddFilterDialog
import uniffi.ehviewer.FilterModeEntry
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.StackEntry

const val FILTER_ADD_TAG = "filter-add"

const val FILTER_HELP_TAG = "filter-help"

const val FILTER_TEXT_TAG = "filter-text"

const val FILTER_MODE_TAG = "filter-mode"

const val FILTER_TIP_TAG = "filter-tip"

fun filterDeleteTag(id: Long): String = "filter-delete-$id"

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
              modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp).animated(this),
              color = MaterialTheme.colorScheme.tertiary,
              style = MaterialTheme.typography.titleMedium,
            )
          }
          items(group.filters, key = { it.id }, contentType = { "filter" }) { filter ->
            Row(
              modifier =
                Modifier.fillMaxWidth().animated(this).clickable { page.toggle(filter.id) },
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

@Composable
private fun Modifier.animated(scope: androidx.compose.foundation.lazy.LazyItemScope): Modifier =
  if (LocalAnimateItems.current)
    with(scope) {
      animateItem(fadeInSpec = tween(), placementSpec = tween(), fadeOutSpec = tween())
    }
  else this

/** What the dialog that adds a filter holds: the index of the [chosen] mode and the [textField]. */
@Stable
private class AddFilterForm(
  private val modes: List<FilterModeEntry>,
  private val chosen: MutableIntState,
  val textField: TextFieldState,
) {
  val modeField = TextFieldState(mode.label)

  val mode: FilterModeEntry
    get() = modes[chosen.intValue]

  fun choose(entry: FilterModeEntry) {
    chosen.intValue = modes.indexOf(entry)
    modeField.setTextAndPlaceCursorAtEnd(entry.label)
  }
}

/** The form for a filter of one of [modes]; its input outlives the activity, not the process. */
@Composable
private fun rememberAddFilterForm(modes: List<FilterModeEntry>): AddFilterForm {
  val chosen = key(processToken) { rememberSaveable { mutableIntStateOf(0) } }
  val textField = rememberDialogFieldState()
  return remember(modes) { AddFilterForm(modes, chosen, textField) }
}

@Composable
private fun AddDialog(dialog: AddFilterDialog, page: FilterPageInterface, labels: DialogLabels) {
  val form = rememberAddFilterForm(dialog.modes)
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

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun AddFilterBody(dialog: AddFilterDialog, form: AddFilterForm) {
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
