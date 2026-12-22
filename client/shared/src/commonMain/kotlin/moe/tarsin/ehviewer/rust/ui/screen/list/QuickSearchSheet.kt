package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.DraggableRow
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.SideSheetRow
import moe.tarsin.ehviewer.rust.ui.component.drawerTopAppBarColors
import moe.tarsin.ehviewer.rust.ui.component.rememberRowDrag
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.QuickChoice
import uniffi.ehviewer.QuickSnapshot

/** The test tag of the quick search sheet's help button. */
const val QUICK_HELP_TAG = "quick-help"

/** The test tag of the quick search sheet's add button. */
const val QUICK_ADD_TAG = "quick-add"

/** The test tag of the quick search sheet's empty tip. */
const val QUICK_TIP_TAG = "quick-tip"

/** The test tag of the quick search at [index]. */
fun quickTag(index: Int): String = "quick-$index"

/** The test tag of the drag handle of the quick search at [index]. */
fun quickHandleTag(index: Int): String = "quick-handle-$index"

/**
 * The side sheet of the quick searches: a bar with the help and add buttons over the saved
 * searches, which a tap opens, a swipe to the start deletes after a question and a drag on the
 * handle reorders. [firstVisible] is the index of the first gallery the list shows, which the add
 * button passes on.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun QuickSearchSheet(
  sheet: QuickSnapshot,
  visible: Boolean,
  onDismiss: () -> Unit,
  search: ListSearchInterface,
  firstVisible: () -> Int,
) {
  LaunchedEffect(visible) { if (visible) search.quickSheetShown() }
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    TopAppBar(
      title = { Text(sheet.title) },
      actions = {
        IconButton(
          onClick = search::quickHelp,
          modifier = Modifier.testTag(QUICK_HELP_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(EhIcons.Help, contentDescription = sheet.helpText)
        }
        IconButton(
          onClick = { search.quickAdd(firstVisible().toUInt()) },
          modifier = Modifier.testTag(QUICK_ADD_TAG),
          shapes = IconButtonDefaults.shapes(),
          enabled = sheet.addEnabled,
        ) {
          Icon(Icons.Default.Add, contentDescription = sheet.addText)
        }
      },
      windowInsets = WindowInsets(),
      colors = drawerTopAppBarColors(),
    )
    Box(Modifier.fillMaxSize()) {
      QuickRows(
        sheet.rows,
        onTap = {
          onDismiss()
          search.quickTapped(it.toUInt())
        },
        onSwipe = { search.quickSwiped(it.toUInt()) },
        onMove = { from, to -> search.quickMoved(from.toUInt(), to.toUInt()) },
      )
      sheet.emptyTip?.let {
        Text(it, Modifier.align(Alignment.Center).testTag(QUICK_TIP_TAG))
      }
    }
  }
}

/** The rows of the sheet; a row dragged by its handle moves by whole rows. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun QuickRows(
  rows: List<QuickChoice>,
  onTap: (Int) -> Unit,
  onSwipe: (Int) -> Unit,
  onMove: (Int, Int) -> Unit,
) {
  val list = rememberLazyListState()
  val drag = rememberRowDrag(list)
  LazyColumn(
    modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp),
    state = list,
    contentPadding = WindowInsets.systemBars.only(WindowInsetsSides.Bottom).asPaddingValues(),
  ) {
    itemsIndexed(
      rows,
      key = { _, row -> row.id },
      contentType = { _, _ -> "quick" },
    ) { index, row ->
      DraggableRow(drag, index, rows.size, onSwipe = { onSwipe(index) }) { dragged, elevation ->
        SideSheetRow(
          text = row.name,
          selected = false,
          modifier =
            dragged.clip(CardDefaults.shape).clickable { onTap(index) }.testTag(quickTag(index)),
          shadowElevation = elevation,
          trailing = {
            Icon(
              EhIcons.Reorder,
              contentDescription = null,
              modifier =
                Modifier.testTag(quickHandleTag(index)).then(drag.handle(index, rows.size, onMove)),
            )
          },
        )
      }
    }
  }
}
