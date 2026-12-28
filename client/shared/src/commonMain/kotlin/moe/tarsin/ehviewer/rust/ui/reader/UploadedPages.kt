package moe.tarsin.ehviewer.rust.ui.reader

import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized
import moe.tarsin.ehviewer.rust.ui.image.keepsPages
import moe.tarsin.ehviewer.rust.ui.image.pixelTiles
import uniffi.ehviewer.PageRenderer
import uniffi.ehviewer.PageSize

/**
 * The still pages whose pixels the platform keeps, by the identity of their image. Rust's decoder
 * hands a page over as its decode ends, on the decoder's thread: [upload] copies the pixels once
 * into the strips the viewer draws, so a page is drawn in the frame it enters the viewer. Rust says
 * when an image is neither cached nor shown ([discard]); a viewer that still draws the page keeps
 * its strips alive until it lets go of them. A page [upload] does not take stays with Rust, and the
 * viewer asks for its pixels.
 */
class UploadedPages(private val rows: Int = TILE_ROWS) : PageRenderer {
  private val lock = SynchronizedObject()
  private val pages = HashMap<ULong, PageBitmap>()

  override fun upload(
    image: ULong,
    width: UInt,
    height: UInt,
    layout: PageSize,
    address: ULong,
    hardware: Boolean,
  ): Boolean {
    val w = width.toInt()
    val h = height.toInt()
    if (!keepsPages) return false
    val tiles =
      runCatching { pixelTiles(address, w, h, hardware, rows) }.getOrNull() ?: return false
    val page = PageBitmap(layout.width.toInt(), layout.height.toInt(), tiles)
    synchronized(lock) { pages[image] = page }
    return true
  }

  override fun discard(image: ULong) {
    synchronized(lock) { pages.remove(image) }
  }

  operator fun get(image: ULong): PageBitmap? = synchronized(lock) { pages[image] }
}
