package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized

private fun ImageBitmap.bytes(): Long = width.toLong() * height * BYTES_PER_PIXEL

private const val BYTES_PER_PIXEL = 4

/** A thread-safe LRU cache of decoded images that holds at most [maxBytes]. */
class ImageCache(private val maxBytes: Long) {
  private val lock = SynchronizedObject()
  private val entries = LinkedHashMap<String, ImageBitmap>()
  private var totalBytes: Long = 0

  val size: Long
    get() = synchronized(lock) { totalBytes }

  /** The image under [key], which becomes the most recently used. */
  operator fun get(key: String): ImageBitmap? =
    synchronized(lock) {
      val image = entries.remove(key) ?: return null
      entries[key] = image
      image
    }

  /** Keeps [image] under [key]; an image larger than the whole cache is not kept. */
  fun put(key: String, image: ImageBitmap) {
    synchronized(lock) {
      entries.remove(key)?.let { totalBytes -= it.bytes() }
      if (image.bytes() > maxBytes) return
      entries[key] = image
      totalBytes += image.bytes()
      evictLocked(maxBytes)
    }
  }

  fun trimHalf() {
    synchronized(lock) { evictLocked(totalBytes / 2) }
  }

  fun clear() {
    synchronized(lock) { evictLocked(0) }
  }

  private fun evictLocked(limit: Long) {
    val oldest = entries.entries.iterator()
    while (totalBytes > limit && oldest.hasNext()) {
      totalBytes -= oldest.next().value.bytes()
      oldest.remove()
    }
  }
}
