package moe.tarsin.ehviewer.rust.ui.component.gallery

import uniffi.ehviewer.GalleryAction

/** The answers to the label question of new downloads, which every screen that downloads sends. */
interface DownloadLabelSurface {
  /** The label of the new downloads was picked; row 0 is the default group. */
  fun pickDownloadLabel(row: Int, remember: Boolean)

  /** The question was dismissed. */
  fun dismissSheet()
}

/**
 * The inputs of the gallery action sheet a long press opens, which every screen that lists
 * galleries sends to the handle of its entry.
 */
interface GalleryActionsSurface : DownloadLabelSurface {
  /** An action of the gallery action menu was picked. */
  fun pickAction(action: GalleryAction)

  /** The row of the favorite question was picked, with the note typed there. */
  fun pickFavoriteSlot(row: Int, note: String)

  /** The removal of the download was confirmed. */
  fun confirmRemove(files: Boolean)

  /** The label to move the download to was picked; row 0 is the default group. */
  fun pickMoveLabel(row: Int)
}
