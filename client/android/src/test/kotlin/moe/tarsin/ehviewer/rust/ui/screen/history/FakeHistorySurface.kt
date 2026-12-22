package moe.tarsin.ehviewer.rust.ui.screen.history

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntryActions
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntrySearch
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeGallery
import moe.tarsin.ehviewer.rust.ui.viewOf
import moe.tarsin.ehviewer.rust.ui.wholeList
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.BarSnapshot
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.HistoryDialog
import uniffi.ehviewer.HistoryScreenInterface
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
    patch = wholeList(count),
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

/** A history screen whose snapshot a test sets and whose inputs it records. */
class FakeHistorySurface(initial: HistorySnapshot? = fakeHistorySnapshot()) :
  HistoryScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  val view = viewOf<HistoryScreenInterface, HistorySnapshot>(this, state)
  val bar = FakeEntrySearch(calls)
  val actions = FakeEntryActions(calls, notice = "dismiss-sheet-notice")

  override fun snapshot(held: ULong) = state.value

  override fun itemShown(index: UInt) {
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

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }
}
