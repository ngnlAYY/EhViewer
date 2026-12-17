package moe.tarsin.ehviewer.rust.ui.image

import uniffi.ehviewer.DecodedImage
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.ThumbnailKey

/** An image that did not load; the message is for the log. */
class ImageLoadException(message: String) : Exception(message)

/**
 * What the UI needs of the Rust image loader: the decoded pixels of a thumbnail by its key, the
 * disk warm-up of the thumbnails a list is about to show, and the memory the cache of decoded
 * images may fill. Rust fetches, caches on disk and decodes; the UI keeps the pixels it shows.
 */
interface ImageSource {
  /** The thumbnail [key] decoded; cancelling the caller cancels the request. */
  suspend fun load(key: ThumbnailKey): DecodedImage

  /** The picture at [address], such as an avatar, decoded; cancelling the caller cancels it. */
  suspend fun loadPicture(address: String): DecodedImage

  /** The image of the preview [key] decoded whole, a sprite included; the caller crops. */
  suspend fun loadPreview(key: PreviewKey): DecodedImage

  /** Loads the thumbnails [keys] into the disk cache. */
  fun prefetch(keys: List<ThumbnailKey>)

  /** Loads the previews [keys] into the disk cache. */
  fun prefetchPreviews(keys: List<PreviewKey>)

  /** The bytes of decoded images the memory cache may hold; 0 before the services run. */
  val memoryBudget: Long

  /** The platform's memory pressure at Android trim [level]. */
  fun trimMemory(level: Int)
}
