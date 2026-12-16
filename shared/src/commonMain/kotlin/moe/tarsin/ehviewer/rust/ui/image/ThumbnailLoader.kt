package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.ImageBitmap
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.ThumbnailKey

/** The first Android trim level at which the application is in the background. */
private const val TRIM_UI_HIDDEN = 20

/** The first trim level at which the application is cached and may be killed. */
private const val TRIM_BACKGROUND = 40

/** The first trim level at which the foreground application runs low. */
private const val TRIM_RUNNING_LOW = 10

/**
 * The thumbnail loader every list and the reader share: a memory cache of the images shown, sized
 * as the Rust core's budget (a quarter of the heap, 15% on a low-RAM device), over the
 * [ImageSource].
 */
class ThumbnailLoader(private val source: ImageSource) {
  private val cache by lazy { ImageCache(source.memoryBudget) }

  /** The image of [key] when the memory cache holds it. */
  fun cached(key: ThumbnailKey): ImageBitmap? = cache[key.key]

  /**
   * The image of [key], from the memory cache or decoded by Rust; cancelling the caller cancels the
   * request.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun load(key: ThumbnailKey): ImageBitmap {
    cached(key)?.let {
      return it
    }
    val image = source.load(key).toImageBitmap()
    cache.put(key.key, image)
    return image
  }

  /** The picture at [address] when the memory cache holds it. */
  fun cachedPicture(address: String): ImageBitmap? = cache[address]

  /**
   * The picture at [address], from the memory cache or decoded by Rust.
   *
   * @throws ImageLoadException when the picture does not load.
   */
  suspend fun loadPicture(address: String): ImageBitmap {
    cachedPicture(address)?.let {
      return it
    }
    val image = source.loadPicture(address).toImageBitmap()
    cache.put(address, image)
    return image
  }

  /** The image of the preview [key] when the memory cache holds it. */
  fun cachedPreview(key: PreviewKey): ImageBitmap? = cache[previewCacheKey(key)]

  /**
   * The image of the preview [key], whole: the previews cut from one sprite share one decoded
   * image, and the caller shows its clip.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun loadPreview(key: PreviewKey): ImageBitmap {
    cachedPreview(key)?.let {
      return it
    }
    val image = source.loadPreview(key).toImageBitmap()
    cache.put(previewCacheKey(key), image)
    return image
  }

  /** Warms the disk cache with the thumbnails [keys]. */
  fun prefetch(keys: List<ThumbnailKey>) = source.prefetch(keys)

  /** Warms the disk cache with the previews [keys]. */
  fun prefetchPreviews(keys: List<PreviewKey>) = source.prefetchPreviews(keys)

  /** Reacts to the platform's memory pressure at Android trim [level]. */
  fun trimMemory(level: Int) {
    source.trimMemory(level)
    when {
      level >= TRIM_BACKGROUND -> cache.clear()
      level >= TRIM_RUNNING_LOW && level < TRIM_UI_HIDDEN -> cache.trimTo(cache.size / 2)
    }
  }
}

private fun previewCacheKey(key: PreviewKey): String = "preview:" + key.url

/** The loader of the application's thumbnails; the application root provides it. */
val LocalThumbnailLoader =
  staticCompositionLocalOf<ThumbnailLoader> { error("no thumbnail loader") }
