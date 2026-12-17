package moe.tarsin.ehviewer.rust.ui.screen.history

import kotlinx.coroutines.flow.Flow
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryActionsSurface
import uniffi.ehviewer.HistorySnapshot

/**
 * What the history screen reads of the handle of its entry and the inputs it sends. The snapshot is
 * Rust's: it is read again whenever the entry's view data changed.
 */
interface HistorySurface : GalleryActionsSurface {
  /** The history as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<HistorySnapshot?>

  /** The gallery at [index] shows. */
  fun itemShown(index: Int)

  /** The tap of the failed body. */
  fun retry()

  /** The gallery [gid] was tapped. */
  fun openItem(gid: Long)

  /** The gallery [gid] was long-pressed. */
  fun longPress(gid: Long)

  /** The gallery [gid] was swiped away. */
  fun dismissItem(gid: Long)

  /** The clear button. */
  fun clearTapped()

  /** The answer to the question whether to clear the history. */
  fun answerClear(confirmed: Boolean)

  /** The bar expanded or collapsed. */
  fun setExpanded(expanded: Boolean)

  /** The field's text changed. */
  fun textChanged(text: String)

  /** The keyboard's search action with the field's text. */
  fun submit(text: String)

  /** The suggestion at [row] was tapped. */
  fun tapSuggestion(row: Int)

  /** The delete button of the recorded search at [row] was tapped. */
  fun deleteSuggestion(row: Int)

  /** The answer to the question whether to delete a recorded search. */
  fun answerSearchDelete(confirmed: Boolean)

  /** The image search button. */
  fun openImageSearch()

  /** The message of the history was shown. */
  fun dismissNotice()

  /** The message of the action sheet was shown. */
  fun dismissSheetNotice()
}
