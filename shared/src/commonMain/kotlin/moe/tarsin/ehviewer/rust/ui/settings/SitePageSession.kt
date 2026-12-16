package moe.tarsin.ehviewer.rust.ui.settings

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.SitePageSnapshot

/** What a site page's screen reads of its entry and the inputs it sends. */
interface SitePageSession {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<SitePageSnapshot?>

  /** The snapshot now. */
  fun read(): SitePageSnapshot?

  /** The window area the page fills, in pixels. */
  fun place(area: PageArea)

  /** The apply action of the top bar. */
  fun apply()

  /** The message was shown. */
  fun dismissNotice()

  /** The back button of the top bar. */
  fun back()
}
