package moe.tarsin.ehviewer.rust.ui.screen

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ThumbnailKey

/**
 * What the gallery list screen reads of the handle of its entry and the inputs it sends. The
 * snapshot is Rust's: it is read again whenever the entry's view data changed.
 */
interface GalleryListSurface {
  /** The list as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<GalleryListSnapshot?>

  /** The thumbnails around the gallery at [index], to warm while it shows. */
  fun prefetch(index: Int): List<ThumbnailKey>

  /** The gallery at [index] shows. */
  fun itemShown(index: Int)

  /** The retry button or the tap of a failed load. */
  fun retry()

  /** The list was pulled down. */
  fun pull()

  /** The gallery at [index] was tapped. */
  fun openItem(index: Int)

  /** The gallery at [index] was long-pressed. */
  fun longPress(index: Int)

  /** The toplist [keyword] was picked. */
  fun pickToplist(keyword: String)

  /** An action button was tapped. */
  fun fab(fab: ListFab)

  /** Hides or shows the action buttons. */
  fun setFabsHidden(hidden: Boolean)

  /** Opens or closes the action buttons' menu. */
  fun setFabsExpanded(expanded: Boolean)

  /** The page dialog's input was confirmed. */
  fun submitPage(input: String)

  /** The date dialog's pick, as `yyyy-MM-dd`. */
  fun pickDate(date: String)

  /** The page or date dialog was cancelled. */
  fun cancelDialog()

  /** Shows the list as a grid or with details. */
  fun setGrid(grid: Boolean)

  /** An action of the gallery action menu was picked. */
  fun pickAction(action: GalleryAction)

  /** The label of a new download was picked; row 0 is the default group. */
  fun pickDownloadLabel(row: Int, remember: Boolean)

  /** The row of the favorite question was picked, with the note typed there. */
  fun pickFavoriteSlot(row: Int, note: String)

  /** The removal of the download was confirmed. */
  fun confirmRemove(files: Boolean)

  /** The label to move the download to was picked; row 0 is the default group. */
  fun pickMoveLabel(row: Int)

  /** The question of the action sheet was dismissed. */
  fun dismissSheet()

  /** The message of the action sheet was shown. */
  fun dismissNotice()
}
