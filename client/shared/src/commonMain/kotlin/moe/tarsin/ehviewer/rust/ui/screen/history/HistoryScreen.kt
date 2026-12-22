package moe.tarsin.ehviewer.rust.ui.screen.history

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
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
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.EmptyState
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.LoadingIndicator
import moe.tarsin.ehviewer.rust.ui.component.gallery.ActionSheetDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.FailureWidth
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.card
import moe.tarsin.ehviewer.rust.ui.component.gallery.listItemHeight
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.screen.list.toSuggestions
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.HistoryDialog
import uniffi.ehviewer.HistoryScreenInterface
import uniffi.ehviewer.HistorySnapshot

/** The test tag of the search bar's clear all button. */
const val HISTORY_CLEAR_TAG = "history-clear"

/** The test tag of the progress under the last gallery. */
const val HISTORY_FOOTER_TAG = "history-footer"

/** The test tag of the confirm button of the history's questions. */
const val HISTORY_CONFIRM_TAG = "history-confirm"

/**
 * The history of an entry: the search bar over the visited galleries, newest first, each a card of
 * the gallery list that a swipe to the left deletes, with the clear all button, its question and
 * the empty state. The state is the snapshot of [view]; the search bar's inputs go to [bar] and the
 * action sheet's to [actions]. [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryScreen(
  view: EntryView<HistoryScreenInterface, HistorySnapshot>,
  bar: EntrySearchInterface,
  actions: EntryActionsInterface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val state = view.shown() ?: return
  val history = view.handle
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, state.bar.text, bar::setText)
  val offset = rememberSearchBarOffset()
  val list = rememberLazyListState()
  Box(modifier.fillMaxSize()) {
    SearchBarScreen(
      state = field,
      title = state.title,
      hint = state.searchHint,
      expanded = state.bar.expanded,
      onExpandedChange = bar::setExpanded,
      onSearch = bar::submit,
      onMenu = onMenu,
      suggestions = state.bar.suggestions.toSuggestions(),
      onSuggestion = { bar.tapSuggestion(it.toUInt()) },
      onDeleteSuggestion = { bar.deleteSuggestion(it.toUInt()) },
      onImageSearch = bar::openImageSearch,
      modifier = Modifier.fillMaxSize(),
      offset = offset,
      trailing = {
        IconButton(
          onClick = history::clearTapped,
          modifier = Modifier.testTag(HISTORY_CLEAR_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(EhIcons.ClearAll, contentDescription = null)
        }
      },
    ) { barPadding ->
      HistoryContent(
        state,
        history,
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
    NoticeEffect(state.notice, history::dismissNotice)
    NoticeEffect(state.actions.notice, actions::dismissNotice)
  }
  state.dialog?.let { HistoryDialogs(it, history, bar, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, actions, labels) }
}

/** The galleries, or what stands in their place, under the search bar's frame. */
@Composable
private fun HistoryContent(
  state: HistorySnapshot,
  history: HistoryScreenInterface,
  margin: Dp,
  padding: PaddingValues,
  list: LazyListState,
) {
  val itemHeight = listItemHeight(state.layout.thumbSize)
  LaunchedEffect(list, history) {
    snapshotFlow { list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1 }
      .distinctUntilChanged()
      .collect { index -> if (index >= 0) history.itemShown(index.toUInt()) }
  }
  FastScrollLazyColumn(
    modifier = Modifier.fillMaxSize(),
    listModifier = Modifier.testTag(LIST_TAG),
    state = list,
    contentPadding = padding,
    verticalArrangement = Arrangement.spacedBy(DetailInterval),
  ) {
    items(state.items, key = { it.gid }, contentType = { "history" }) { item ->
      val dismiss = rememberSwipeToDismissBoxState()
      LaunchedEffect(state.notice) { if (state.notice != null) dismiss.reset() }
      SwipeToDismissBox(
        state = dismiss,
        backgroundContent = {},
        modifier = itemAnimation(),
        enableDismissFromStartToEnd = false,
        onDismiss = { value ->
          if (value == SwipeToDismissBoxValue.EndToStart) history.dismissItem(item.gid)
        },
      ) {
        GalleryListItem(
          data = item.card(grid = false),
          onClick = { history.openItem(item.gid) },
          onLongClick = { history.longPress(item.gid) },
          modifier =
            Modifier.padding(horizontal = margin).height(itemHeight).testTag(historyTag(item.gid)),
        ) { thumbnail ->
          ThumbnailImage(item.thumbnail, thumbnail)
        }
      }
    }
    if (state.loadingMore) {
      item(key = "footer", contentType = "footer") {
        Box(Modifier.fillMaxWidth().testTag(HISTORY_FOOTER_TAG)) { LoadingIndicator() }
      }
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
            .clickable(onClick = history::retry)
            .testTag(LIST_FAILURE_TAG),
        )
      }
    is HistoryBody.Empty ->
      EmptyState(
        text = body.message,
        modifier = Modifier.padding(padding),
        icon = EhIcons.HistoryBook,
        horizontalPadding = margin,
      )
  }
}

/** The test tag of the gallery [gid] of the history. */
fun historyTag(gid: Long): String = "history-$gid"

/** The question the history asks. */
@Composable
private fun HistoryDialogs(
  dialog: HistoryDialog,
  history: HistoryScreenInterface,
  bar: EntrySearchInterface,
  labels: DialogLabels,
) {
  when (dialog) {
    is HistoryDialog.ConfirmClear ->
      HistoryQuestion(dialog.message, dialog.confirm, labels, history::answerClear)
    is HistoryDialog.DeleteSearch ->
      HistoryQuestion(dialog.message, dialog.confirm, labels, bar::answerDelete)
  }
}

/** A question with [confirm] and the dismiss button; [answer] gets whether it was confirmed. */
@Composable
private fun HistoryQuestion(
  message: String,
  confirm: String,
  labels: DialogLabels,
  answer: (Boolean) -> Unit,
) {
  ConfirmDialog(
    message = message,
    confirmText = confirm,
    dismissText = labels.dismiss,
    onConfirm = { answer(true) },
    onDismiss = { answer(false) },
    confirmModifier = Modifier.testTag(HISTORY_CONFIRM_TAG),
  )
}
