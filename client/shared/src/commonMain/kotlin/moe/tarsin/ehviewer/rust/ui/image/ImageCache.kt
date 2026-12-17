package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap

/** The bytes an image takes: four per pixel. */
private fun ImageBitmap.bytes(): Long = width.toLong() * height * BYTES_PER_PIXEL

private const val BYTES_PER_PIXEL = 4

/** A cache of decoded images that holds at most [maxBytes] and drops the least recently used. */
class ImageCache(private val maxBytes: Long) {
  private val entries = LinkedHashMap<String, ImageBitmap>()

  /** The bytes the cached images take. */
  var size: Long = 0
    private set

  /** The image under [key], which becomes the most recently used. */
  operator fun get(key: String): ImageBitmap? {
    val image = entries.remove(key) ?: return null
    entries[key] = image
    return image
  }

  /** Keeps [image] under [key]; an image larger than the whole cache is not kept. */
  fun put(key: String, image: ImageBitmap) {
    entries.remove(key)?.let { size -= it.bytes() }
    if (image.bytes() > maxBytes) return
    entries[key] = image
    size += image.bytes()
    trimTo(maxBytes)
  }

  /** Drops the least recently used images until at most [limit] bytes remain. */
  fun trimTo(limit: Long) {
    val oldest = entries.entries.iterator()
    while (size > limit && oldest.hasNext()) {
      size -= oldest.next().value.bytes()
      oldest.remove()
    }
  }

  /** Drops every image. */
  fun clear() = trimTo(0)
}
