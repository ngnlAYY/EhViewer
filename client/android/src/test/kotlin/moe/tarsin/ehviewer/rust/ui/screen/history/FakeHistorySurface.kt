package moe.tarsin.ehviewer.rust.ui.screen.history

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeGallery
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.BarSnapshot
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.HistoryDialog
import uniffi.ehviewer.HistorySnapshot
import uniffi.ehviewer.ListLayout
import uniffi.ehviewer.SuggestionRow

/** A fake history snapshot with [count] items. */
fun fakeHistorySnapshot(
  count: Int = 6,
  body: HistoryBody = if (count == 0) HistoryBody.Empty("No history") else HistoryBody.Rows,
  loadingMore: Boolean = false,
  animateItems: Boolean = true,
  expanded: Boolean = false,
  searchText: String = "",
  suggestions: List<SuggestionRow> = emptyList(),
  dialog: HistoryDialog? = null,
  notice: String? = null,
  actions: ActionsSnapshot = ActionsSnapshot(null, null),
) =
  HistorySnapshot(
    title = "History",
    searchHint = "Search history",
    body = body,
    items = List(count, ::fakeGallery),
    loadingMore = loadingMore,
    layout = ListLayout(grid = false, thumbColumns = 3u, wideColumns = true, thumbSize = 40u),
    animateItems = animateItems,
    bar =
      BarSnapshot(
        expanded = expanded,
        text = searchText,
        suggestions = suggestions,
        imageSearchOffered = searchText.isEmpty(),
      ),
    dialog = dialog,
    notice = notice,
    actions = actions,
  )

/** A history surface whose snapshot a test sets and whose inputs it records. */
class FakeHistorySurface(initial: HistorySnapshot? = fakeHistorySnapshot()) : HistorySurface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()

  override val snapshot: Flow<HistorySnapshot?>
    get() = state

  override fun itemShown(index: Int) {
    calls += "shown:$index"
  }

  override fun retry() {
    calls += "retry"
  }

  override fun openItem(gid: Long) {
    calls += "open:$gid"
  }

  override fun longPress(gid: Long) {
    calls += "long:$gid"
  }

  override fun dismissItem(gid: Long) {
    calls += "dismiss:$gid"
  }

  override fun clearTapped() {
    calls += "clear"
  }

  override fun answerClear(confirmed: Boolean) {
    calls += "answer-clear:$confirmed"
  }

  override fun setExpanded(expanded: Boolean) {
    calls += "expanded:$expanded"
  }

  override fun textChanged(text: String) {
    calls += "text:$text"
  }

  override fun submit(text: String) {
    calls += "submit:$text"
  }

  override fun tapSuggestion(row: Int) {
    calls += "suggestion:$row"
  }

  override fun deleteSuggestion(row: Int) {
    calls += "delete-suggestion:$row"
  }

  override fun answerSearchDelete(confirmed: Boolean) {
    calls += "search-delete:$confirmed"
  }

  override fun openImageSearch() {
    calls += "image-search"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }

  override fun dismissSheetNotice() {
    calls += "dismiss-sheet-notice"
  }

  override fun pickAction(action: GalleryAction) {
    calls += "action:$action"
  }

  override fun pickFavoriteSlot(row: Int, note: String) {
    calls += "favorite-slot:$row:$note"
  }

  override fun confirmRemove(files: Boolean) {
    calls += "remove:$files"
  }

  override fun pickMoveLabel(row: Int) {
    calls += "move:$row"
  }

  override fun pickDownloadLabel(row: Int, remember: Boolean) {
    calls += "download-label:$row:$remember"
  }

  override fun dismissSheet() {
    calls += "dismiss-sheet"
  }
}
