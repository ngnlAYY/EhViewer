package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.LocalTip
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.LoadingIndicator
import moe.tarsin.ehviewer.rust.ui.component.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.SearchSuggestion
import moe.tarsin.ehviewer.rust.ui.component.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.HistoryDialog
import uniffi.ehviewer.HistorySnapshot
import uniffi.ehviewer.SuggestionSource

/** The test tag of the search bar's clear all button. */
const val HISTORY_CLEAR_TAG = "history-clear"

/** The test tag of the progress under the last gallery. */
const val HISTORY_FOOTER_TAG = "history-footer"

/** The test tag of the confirm button of the history's questions. */
const val HISTORY_CONFIRM_TAG = "history-confirm"

/**
 * The history of an entry: the search bar over the visited galleries, newest first, each a card of
 * the gallery list that a swipe to the left deletes, with the clear all button, its question and
 * the empty state. The state is the [surface]'s snapshot; [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryScreen(
  surface: HistorySurface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val snapshot by surface.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, state.bar.text, surface::textChanged)
  val offset = rememberSearchBarOffset()
  val list = rememberLazyListState()
  val tip = LocalTip.current
  Box(modifier.fillMaxSize()) {
    SearchBarScreen(
      state = field,
      title = state.title,
      hint = state.searchHint,
      expanded = state.bar.expanded,
      onExpandedChange = surface::setExpanded,
      onSearch = surface::submit,
      onMenu = onMenu,
      suggestions =
        state.bar.suggestions.map {
          SearchSuggestion(
            keyword = it.keyword,
            hint = it.hint,
            opensGallery = it.source == SuggestionSource.OPEN_GALLERY,
            deletable = it.source == SuggestionSource.HISTORY,
          )
        },
      onSuggestion = surface::tapSuggestion,
      onDeleteSuggestion = surface::deleteSuggestion,
      onImageSearch = surface::openImageSearch,
      modifier = Modifier.fillMaxSize(),
      offset = offset,
      trailing = {
        IconButton(
          onClick = surface::clearTapped,
          modifier = Modifier.testTag(HISTORY_CLEAR_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(EhIcons.ClearAll, contentDescription = null)
        }
      },
    ) { barPadding ->
      HistoryContent(
        state,
        surface,
        margin,
        PaddingValues(
          start = navigation.calculateStartPadding(direction),
          top = barPadding.calculateTopPadding(),
          end = navigation.calculateEndPadding(direction),
          bottom = navigation.calculateBottomPadding(),
        ),
        list,
      )
    }
    val notice = state.notice
    LaunchedEffect(notice) {
      if (notice != null) {
        tip(notice)
        surface.dismissNotice()
      }
    }
    val sheetNotice = state.actions.notice
    LaunchedEffect(sheetNotice) {
      if (sheetNotice != null) {
        tip(sheetNotice)
        surface.dismissSheetNotice()
      }
    }
  }
  state.dialog?.let { HistoryDialogs(it, surface, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, surface, labels) }
}

/** The galleries, or what stands in their place, under the search bar's frame. */
@Composable
private fun HistoryContent(
  state: HistorySnapshot,
  surface: HistorySurface,
  margin: Dp,
  padding: PaddingValues,
  list: LazyListState,
) {
  val itemHeight = listItemHeight(state.layout.thumbSize)
  LaunchedEffect(list, surface) {
    snapshotFlow { list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1 }
      .distinctUntilChanged()
      .collect { index -> if (index >= 0) surface.itemShown(index) }
  }
  FastScrollLazyColumn(
    modifier = Modifier.fillMaxSize(),
    listModifier = Modifier.testTag(LIST_TAG),
    state = list,
    contentPadding = padding,
    verticalArrangement = Arrangement.spacedBy(DetailInterval),
  ) {
    items(state.items, key = { it.gid }) { item ->
      val dismiss = rememberSwipeToDismissBoxState()
      LaunchedEffect(state.notice) { if (state.notice != null) dismiss.reset() }
      SwipeToDismissBox(
        state = dismiss,
        backgroundContent = {},
        modifier = if (state.animateItems) Modifier.animateItem() else Modifier,
        enableDismissFromStartToEnd = false,
        onDismiss = { value ->
          if (value == SwipeToDismissBoxValue.EndToStart) surface.dismissItem(item.gid)
        },
      ) {
        GalleryListItem(
          data = item.card(grid = false),
          onClick = { surface.openItem(item.gid) },
          onLongClick = { surface.longPress(item.gid) },
          modifier =
            Modifier.padding(horizontal = margin).height(itemHeight).testTag(historyTag(item.gid)),
        ) { thumbnail ->
          ThumbnailImage(item.thumbnail, thumbnail.fillMaxHeight())
        }
      }
    }
    if (state.loadingMore) {
      item { Box(Modifier.fillMaxWidth().testTag(HISTORY_FOOTER_TAG)) { LoadingIndicator() } }
    }
  }
  when (val body = state.body) {
    HistoryBody.Spinner,
    HistoryBody.Rows -> Unit
    is HistoryBody.Failed ->
      Surface(Modifier.fillMaxSize()) {
        ErrorTip(
          body.message,
          Modifier.widthIn(max = FailureWidth)
            .clip(MaterialTheme.shapes.small)
            .clickable(onClick = surface::retry)
            .testTag(LIST_FAILURE_TAG),
        )
      }
    is HistoryBody.Empty -> EmptyHistory(body.message, margin, Modifier.padding(padding))
  }
}

/** The big icon and the text of a history without galleries. */
@Composable
private fun EmptyHistory(message: String, margin: Dp, modifier: Modifier = Modifier) {
  Column(
    modifier.padding(horizontal = margin).fillMaxSize(),
    verticalArrangement = Arrangement.Center,
    horizontalAlignment = Alignment.CenterHorizontally,
  ) {
    Icon(
      EhIcons.HistoryBook,
      contentDescription = null,
      modifier = Modifier.padding(16.dp).size(EmptyIconSize),
      tint = MaterialTheme.colorScheme.primary,
    )
    Text(message, style = MaterialTheme.typography.headlineMedium)
  }
}

/** The size of the empty history's icon. */
private val EmptyIconSize = 120.dp

/** The test tag of the gallery [gid] of the history. */
fun historyTag(gid: Long): String = "history-$gid"

/** The question the history asks. */
@Composable
private fun HistoryDialogs(dialog: HistoryDialog, surface: HistorySurface, labels: DialogLabels) {
  when (dialog) {
    is HistoryDialog.ConfirmClear ->
      Question(dialog.message, dialog.confirm, labels, surface::answerClear)
    is HistoryDialog.DeleteSearch ->
      Question(dialog.message, dialog.confirm, labels, surface::answerSearchDelete)
  }
}

@Composable
private fun Question(
  message: String,
  confirm: String,
  labels: DialogLabels,
  answer: (Boolean) -> Unit,
) {
  EhAlertDialog(
    onDismissRequest = { answer(false) },
    onConfirm = { answer(true) },
    confirmText = confirm,
    dismissText = labels.dismiss,
    confirmModifier = Modifier.testTag(HISTORY_CONFIRM_TAG),
  ) {
    Text(message)
  }
}
