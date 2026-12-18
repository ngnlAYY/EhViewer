package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized

/** The bytes of converted page bitmaps the reader keeps outside the Rust page cache. */
internal const val PAGE_BITMAP_CACHE_BYTES: Long = 32L * 1024 * 1024

private data class PageBitmapKey(val index: Int, val image: ULong)

/**
 * A bounded LRU cache of pages converted to Compose bitmaps, keyed by the page and the identity of
 * its image. A page that leaves the composition keeps its converted strips here, so scrolling back
 * draws them without another FFI copy and tile upload; a new image of the page has another key.
 */
internal class PageBitmapCache(private val maxBytes: Long = PAGE_BITMAP_CACHE_BYTES) {
  private val lock = SynchronizedObject()
  private val entries = LinkedHashMap<PageBitmapKey, PageBitmap>()
  private var totalBytes = 0L

  /** The bitmap of page [index]'s image [image], which becomes the most recently used. */
  operator fun get(index: Int, image: ULong): PageBitmap? =
    synchronized(lock) {
      val key = PageBitmapKey(index, image)
      val bitmap = entries.remove(key) ?: return@synchronized null
      entries[key] = bitmap
      bitmap
    }

  /** The most recently shown bitmap of page [index], whatever image it came from. */
  fun latest(index: Int): PageBitmap? =
    synchronized(lock) { entries.entries.lastOrNull { it.key.index == index }?.value }

  /** Keeps [bitmap] for page [index]'s image [image]; a bitmap larger than the cache is not kept. */
  fun put(index: Int, image: ULong, bitmap: PageBitmap) {
    val bytes = bytes(bitmap)
    synchronized(lock) {
      val key = PageBitmapKey(index, image)
      entries.remove(key)?.let { totalBytes -= bytes(it) }
      if (bytes > maxBytes) return
      entries[key] = bitmap
      totalBytes += bytes
      val oldest = entries.entries.iterator()
      while (totalBytes > maxBytes && oldest.hasNext()) {
        totalBytes -= bytes(oldest.next().value)
        oldest.remove()
      }
    }
  }

  private fun bytes(bitmap: PageBitmap): Long =
    bitmap.width.toLong() * bitmap.height * BYTES_PER_PIXEL

  private companion object {
    const val BYTES_PER_PIXEL = 4
  }
}

/** The converted page bitmaps of the reader screen being composed. */
internal val LocalPageBitmapCache = staticCompositionLocalOf { PageBitmapCache() }
