package moe.tarsin.ehviewer.rust.ui.screen.search

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.ImageSearchSnapshot

/** What the image search screen reads of the handle of its entry and the inputs it sends. */
interface ImageSearchSurface {
  /** The screen as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<ImageSearchSnapshot?>

  /** The select image button. */
  fun selectImage()

  /** The search button. */
  fun search()

  /** The message was shown. */
  fun dismissNotice()
}
