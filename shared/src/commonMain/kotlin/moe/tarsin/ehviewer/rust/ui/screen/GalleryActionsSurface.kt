package moe.tarsin.ehviewer.rust.ui.screen

import uniffi.ehviewer.GalleryAction

/**
 * The inputs of the gallery action sheet a long press opens, which every screen that lists
 * galleries sends to the handle of its entry.
 */
interface GalleryActionsSurface {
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
}
