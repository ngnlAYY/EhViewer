package com.hippo.ehviewer.ui.settings

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Help
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.FilterAlt
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.util.thenIf
import com.ehviewer.core.util.launch
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.screen.AddFilterError
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.dialog
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlinx.coroutines.CoroutineScope

/**
 * Lists the stored filters by mode and adds, switches and deletes them. Rust owns the screen's
 * state (`eh_domain::screen::filter`); this function renders it, reports taps and runs the store's
 * steps and the dialogs Rust asks for.
 */
@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.FilterScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    val model = rememberFilterScreenModel()
    val store = LocalFilterStore.current
    val dialogState = contextOf<DialogState>()
    val scope = contextOf<CoroutineScope>()
    val animateItems by Settings.animateItems.collectAsState()
    val controller = remember {
      val dialogs =
        object : FilterScreenDialogs {
          override suspend fun add(submit: (FilterMode, String) -> Unit): Nothing =
            with(dialogState) {
              dialog { cont ->
                AddFilterDialog(
                  error = model.view.addError,
                  onSubmit = submit,
                  onDismiss = { cont.cancel() },
                )
              }
            }

          override suspend fun confirmDelete(text: String) =
            with(dialogState) {
              awaitConfirmationOrCancel(confirmText = R.string.delete) {
                Text(text = stringResource(id = R.string.delete_filter, text))
              }
            }
        }
      FilterController(model, store, dialogs, scope)
    }
    LaunchedEffect(Unit) { controller.launched() }

    Scaffold(
      topBar = {
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.filter)) },
          navigationIcon = { NavigationIcon() },
          actions = {
            IconButton(
              onClick = {
                launch {
                  awaitConfirmationOrCancel(title = R.string.filter, showCancelButton = false) {
                    Text(text = stringResource(id = R.string.filter_tip))
                  }
                }
              },
              shapes = IconButtonDefaults.shapes(),
            ) {
              Icon(imageVector = Icons.AutoMirrored.Default.Help, contentDescription = null)
            }
          },
          scrollBehavior = scrollBehavior,
        )
      },
      floatingActionButton = {
        FloatingActionButton(onClick = controller::addTapped) {
          Icon(imageVector = Icons.Default.Add, contentDescription = null)
        }
      },
    ) { paddingValues ->
      val view = model.view
      if (view.loaded) {
        LazyColumn(
          modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
          contentPadding = paddingValues,
        ) {
          view.groups.forEach { group ->
            val filterMode = group.mode.mode
            val title =
              when (filterMode) {
                FilterMode.TITLE -> R.string.filter_title
                FilterMode.UPLOADER -> R.string.filter_uploader
                FilterMode.TAG -> R.string.filter_tag
                FilterMode.TAG_NAMESPACE -> R.string.filter_tag_namespace
                FilterMode.COMMENTER -> R.string.filter_commenter
                FilterMode.COMMENT -> R.string.filter_comment
              }
            item(key = filterMode) {
              Text(
                text = stringResource(id = title),
                modifier =
                  Modifier.padding(horizontal = 24.dp, vertical = 8.dp).thenIf(animateItems) {
                    animateItem()
                  },
                color = MaterialTheme.colorScheme.tertiary,
                style = MaterialTheme.typography.titleMedium,
              )
            }
            items(group.filters, key = { it.id }) { filter ->
              Row(
                modifier =
                  Modifier.fillMaxWidth()
                    .thenIf(animateItems) { animateItem() }
                    .clickable { controller.toggleTapped(filter.id) },
                verticalAlignment = Alignment.CenterVertically,
              ) {
                Checkbox(
                  checked = filter.enable,
                  onCheckedChange = { controller.toggleTapped(filter.id) },
                )
                Text(text = filter.text, modifier = Modifier.weight(1F))
                IconButton(
                  onClick = { controller.deleteTapped(filter.id) },
                  shapes = IconButtonDefaults.shapes(),
                ) {
                  Icon(imageVector = Icons.Default.Delete, contentDescription = null)
                }
              }
            }
          }
          if (view.showTip) {
            item {
              Column(
                modifier = Modifier.padding(paddingValues).fillMaxSize(),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
              ) {
                Spacer(modifier = Modifier.size(80.dp))
                Icon(
                  imageVector = Icons.Default.FilterAlt,
                  contentDescription = null,
                  modifier = Modifier.padding(16.dp).size(120.dp),
                  tint = MaterialTheme.colorScheme.primary,
                )
                Text(
                  text = stringResource(id = R.string.filter),
                  style = MaterialTheme.typography.headlineMedium,
                )
              }
            }
          }
        }
      }
    }
  }

/** The add dialog: a mode and a text, sent to [onSubmit] each time its button is tapped. */
@Composable
private fun AddFilterDialog(
  error: AddFilterError?,
  onSubmit: (FilterMode, String) -> Unit,
  onDismiss: () -> Unit,
) {
  val types = stringArrayResource(id = com.hippo.ehviewer.R.array.filter_entries)
  val type = rememberTextFieldState(types[0])
  val state = rememberTextFieldState()
  AlertDialog(
    onDismissRequest = onDismiss,
    confirmButton = {
      TextButton(
        onClick = { onSubmit(FilterMode.entries[types.indexOf(type.text)], state.text.toString()) },
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(text = stringResource(id = R.string.add))
      }
    },
    dismissButton = {
      TextButton(onClick = onDismiss, shapes = ButtonDefaults.shapes()) {
        Text(text = stringResource(id = android.R.string.cancel))
      }
    },
    title = { Text(text = stringResource(id = R.string.add_filter)) },
    text = {
      var expanded by remember { mutableStateOf(false) }
      Column {
        ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = !expanded }) {
          OutlinedTextField(
            modifier = Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
            readOnly = true,
            state = type,
            label = { Text(text = stringResource(id = R.string.filter_label)) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
            colors = ExposedDropdownMenuDefaults.outlinedTextFieldColors(),
          )
          ExposedDropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            types.forEach {
              DropdownMenuItem(
                text = { Text(text = it) },
                onClick = {
                  expanded = false
                  type.setTextAndPlaceCursorAtEnd(it)
                },
                contentPadding = ExposedDropdownMenuDefaults.ItemContentPadding,
              )
            }
          }
        }
        Spacer(modifier = Modifier.size(16.dp))
        val message =
          when (error) {
            AddFilterError.EMPTY -> stringResource(R.string.text_is_empty)
            AddFilterError.EXISTS -> stringResource(R.string.label_text_exist)
            null -> null
          }
        val isError = message != null
        OutlinedTextField(
          state = state,
          label = { Text(text = stringResource(id = R.string.filter_text)) },
          supportingText = { message?.let { Text(text = it) } },
          trailingIcon = {
            if (isError) {
              Icon(imageVector = Icons.Filled.Info, contentDescription = null)
            }
          },
          isError = isError,
          lineLimits = TextFieldLineLimits.SingleLine,
          keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        )
      }
    },
  )
}
