package moe.tarsin.ehviewer.rust.ui.screen.downloads

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.FakeEntryUpdate
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntryActions
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntrySearch
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeKey
import moe.tarsin.ehviewer.rust.ui.viewOf
import moe.tarsin.ehviewer.rust.ui.wholeList
import uniffi.ehviewer.BarSnapshot
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DownloadsBody
import uniffi.ehviewer.DownloadsButton
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsDialog
import uniffi.ehviewer.DownloadsFab
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsGroupKind
import uniffi.ehviewer.DownloadsGroupRow
import uniffi.ehviewer.DownloadsMenu
import uniffi.ehviewer.DownloadsProgress
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSheet
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.ListLayout
import uniffi.ehviewer.SuggestionRow

fun fakeDownloadCard(
  index: Int,
  progress: DownloadsProgress = DownloadsProgress.Idle,
  button: DownloadsButton =
    when (index % 3) {
      0 -> DownloadsButton.START
      1 -> DownloadsButton.STOP
      else -> DownloadsButton.DONE
    },
  checked: Boolean = false,
) =
  DownloadsCard(
    gid = index.toLong(),
    title = "Download $index with a title long enough for two lines",
    uploader = "uploader $index",
    disowned = index % 4 == 3,
    rating = 0.5f * (index % 10),
    badge = CategoryColor("DOUJINSHI", 0xFFF44336u),
    favorite = index % 2 == 0,
    thumbnail = fakeKey(index),
    status = if (progress is DownloadsProgress.Idle) "${10 + index}P" else "",
    progress = progress,
    badgePages = "${10 + index}",
    button = button,
    checked = checked,
  )

fun fakeDownloadsSnapshot(
  count: Int = 6,
  grid: Boolean = false,
  body: DownloadsBody =
    if (count == 0) DownloadsBody.Empty("No downloads") else DownloadsBody.Cards,
  fabs: List<DownloadsFabAction> =
    listOf(DownloadsFabAction.SHUFFLE, DownloadsFabAction.SORT, DownloadsFabAction.FILTER),
  fabsExpanded: Boolean = false,
  suggestions: List<SuggestionRow> = emptyList(),
  editable: Boolean = true,
  sheetRows: List<DownloadsGroupRow> =
    listOf(
      DownloadsGroupRow(DownloadsGroupKind.ALL, "", "All", "(6)", true),
      DownloadsGroupRow(DownloadsGroupKind.UNGROUPED, "", "Default", "(2)", false),
      DownloadsGroupRow(DownloadsGroupKind.NAMED, "Favs", "Favs", "(2)", false),
      DownloadsGroupRow(DownloadsGroupKind.NAMED, "Later", "Later", "(2)", false),
    ),
  dialog: DownloadsDialog? = null,
  notice: String? = null,
) =
  DownloadsSnapshot(
    title = "Downloads",
    searchHint = "Search downloads",
    layout = ListLayout(grid = grid, thumbColumns = 3u, wideColumns = true, thumbSize = 40u),
    body = body,
    searchBarResets = 0uL,
    cards = List(count) { fakeDownloadCard(it) },
    patch = wholeList(count),
    selecting = false,
    fab = DownloadsFab(hidden = false, expanded = fabsExpanded, actions = fabs),
    menu =
      DownloadsMenu(
        labels = "Labels",
        startAll = "Start all",
        stopAll = "Stop all",
        resetProgress = "Reset progress",
        startAllReversed = "Start all reversed",
        checkVersions = "Check for newer versions",
      ),
    bar =
      BarSnapshot(
        expanded = false,
        text = "",
        suggestions = suggestions,
      ),
    sheet = DownloadsSheet(title = "Labels", editable = editable, rows = sheetRows),
    dialog = dialog,
    notice = notice,
  )

class FakeDownloadsSurface(initial: DownloadsSnapshot? = fakeDownloadsSnapshot()) :
  DownloadsScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  val view = viewOf<DownloadsScreenInterface, DownloadsSnapshot>(this, state)
  val bar = FakeEntrySearch(calls, prefix = "search-")
  val actions = FakeEntryActions(calls)
  val update = FakeEntryUpdate(calls)

  override fun snapshot(held: ULong) = state.value

  override fun tap(gid: Long) {
    calls += "tap:$gid"
  }

  override fun longPress(gid: Long) {
    calls += "long:$gid"
  }

  override fun openDetail(gid: Long) {
    calls += "detail:$gid"
  }

  override fun openUpdate(gid: Long) {
    calls += "update:$gid"
  }

  override fun start(gid: Long) {
    calls += "start:$gid"
  }

  override fun stop(gid: Long) {
    calls += "stop:$gid"
  }

  override fun fab(action: DownloadsFabAction) {
    calls += "fab:$action"
  }

  override fun setFabExpanded(expanded: Boolean) {
    calls += "fab-expanded:$expanded"
  }

  override fun setFabHidden(hidden: Boolean) {
    calls += "fab-hidden:$hidden"
  }

  override fun toggleGrid() {
    calls += "toggle-grid"
  }

  override fun startAll() {
    calls += "start-all"
  }

  override fun stopAll() {
    calls += "stop-all"
  }

  override fun startAllReversed() {
    calls += "start-all-reversed"
  }

  override fun checkVersions() {
    calls += "check-versions"
  }

  override fun cancelVersionCheck() {
    calls += "cancel-version-check"
  }

  override fun resetProgress() {
    calls += "reset-progress"
  }

  override fun confirmReset() {
    calls += "confirm-reset"
  }

  override fun showAll() {
    calls += "show-all"
  }

  override fun showUngrouped() {
    calls += "show-ungrouped"
  }

  override fun showGroup(name: String) {
    calls += "show-group:$name"
  }

  override fun chooseGrouping() {
    calls += "choose-grouping"
  }

  override fun chooseDefaultLabel() {
    calls += "choose-default-label"
  }

  override fun newLabel() {
    calls += "new-label"
  }

  override fun renameLabel(name: String) {
    calls += "rename-label:$name"
  }

  override fun deleteLabel(name: String) {
    calls += "delete-label:$name"
  }

  override fun moveLabel(from: UInt, to: UInt) {
    calls += "move-label:$from:$to"
  }

  override fun sortPicked(row: UInt, group: Boolean) {
    calls += "sort:$row:$group"
  }

  override fun statePicked(row: UInt) {
    calls += "state:$row"
  }

  override fun groupingPicked(row: UInt) {
    calls += "grouping:$row"
  }

  override fun confirmRemove(files: Boolean) {
    calls += "confirm-remove:$files"
  }

  override fun moveTo(row: UInt) {
    calls += "move-to:$row"
  }

  override fun confirmLabel(text: String) {
    calls += "confirm-label:$text"
  }

  override fun confirmDeleteLabel() {
    calls += "confirm-delete-label"
  }

  override fun defaultLabelPicked(row: UInt) {
    calls += "default-label:$row"
  }

  override fun dismissDialog() {
    calls += "dismiss-dialog"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }
}
