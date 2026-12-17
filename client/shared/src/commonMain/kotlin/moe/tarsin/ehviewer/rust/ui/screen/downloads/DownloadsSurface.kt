package moe.tarsin.ehviewer.rust.ui.screen.downloads

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsSnapshot

/**
 * What the downloads screen reads of the handle of its entry and the inputs it sends. The snapshot
 * is Rust's: it is read again whenever the entry's view data changed.
 */
interface DownloadsSurface {
  /** The screen as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<DownloadsSnapshot?>

  /** The card of the download [gid] was tapped. */
  fun tap(gid: Long)

  /** The card of the download [gid] was long-pressed. */
  fun longPress(gid: Long)

  /** The cover of the download [gid] was tapped, or its grid card long-pressed. */
  fun openDetail(gid: Long)

  /** The button of the card of [gid] starts its download. */
  fun start(gid: Long)

  /** The button of the card of [gid] stops its download. */
  fun stop(gid: Long)

  /** An action of the action button was tapped. */
  fun fab(action: DownloadsFabAction)

  /** The action button opened or closed its menu. */
  fun setFabExpanded(expanded: Boolean)

  /** Hides or shows the action button. */
  fun setFabHidden(hidden: Boolean)

  /** Switches between the cards and the grid. */
  fun toggleGrid()

  /** The menu's start all. */
  fun startAll()

  /** The menu's stop all. */
  fun stopAll()

  /** The menu's start all from the end of the list. */
  fun startAllReversed()

  /** The menu's reset of the reading progress. */
  fun resetProgress()

  /** The confirmation of the reset. */
  fun confirmReset()

  /** The search bar expanded or collapsed. */
  fun setSearchExpanded(expanded: Boolean)

  /** The text of the search field changed. */
  fun searchText(text: String)

  /** The keyboard's search action with the field's text. */
  fun submitSearch(text: String)

  /** The suggestion at [row] was tapped. */
  fun tapSuggestion(row: Int)

  /** The delete button of the recorded search at [row] was tapped. */
  fun deleteSuggestion(row: Int)

  /** The answer to the question whether to delete a recorded search. */
  fun answerSearchDelete(confirmed: Boolean)

  /** The image search button. */
  fun openImageSearch()

  /** The side sheet's row of every download. */
  fun showAll()

  /** The side sheet's row of the downloads without a group. */
  fun showUngrouped()

  /** The side sheet's row of the label or artist [name]. */
  fun showGroup(name: String)

  /** The side sheet's button for what the list groups by. */
  fun chooseGrouping()

  /** The side sheet's button for the label new downloads use. */
  fun chooseDefaultLabel()

  /** The side sheet's button that adds a label. */
  fun newLabel()

  /** The button that renames the label [name]. */
  fun renameLabel(name: String)

  /** The label [name] was swiped away. */
  fun deleteLabel(name: String)

  /** The label at position [from] was dragged to position [to]. */
  fun moveLabel(from: Int, to: Int)

  /** A mode of the sort dialog was picked, with the state of its box. */
  fun sortPicked(row: Int, group: Boolean)

  /** A state of the filter dialog was picked. */
  fun statePicked(row: Int)

  /** A grouping of the grouping dialog was picked. */
  fun groupingPicked(row: Int)

  /** The removal of the selected downloads was confirmed. */
  fun confirmRemove(files: Boolean)

  /** The label to move the selected downloads to was picked; row 0 is the default group. */
  fun moveTo(row: Int)

  /** The name dialog was confirmed with [text]. */
  fun confirmLabel(text: String)

  /** The deletion of a label was confirmed. */
  fun confirmDeleteLabel()

  /** A choice of the default label dialog was picked. */
  fun defaultLabelPicked(row: Int)

  /** The dialog was dismissed. */
  fun dismissDialog()

  /** The message was shown. */
  fun dismissNotice()
}
