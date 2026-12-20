package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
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
 * [ImageSource]. Concurrent requests for the same cache key coalesce onto one in-flight decode,
 * which turns the pixels into an image and caches it on the thread the source answers on.
 */
class ThumbnailLoader(private val source: ImageSource) {
  private class InFlight(var waiters: Int) {
    lateinit var deferred: Deferred<ImageBitmap>
  }

  private val lock = SynchronizedObject()
  private val inFlight = HashMap<String, InFlight>()
  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
  private val cache by lazy { ImageCache(source.memoryBudget) }

  /** The image of [key] when the memory cache holds it. */
  fun cached(key: ThumbnailKey): ImageBitmap? = cache[key.key]

  /**
   * The image of [key], from the memory cache or decoded by Rust; cancelling the caller cancels the
   * request when no other caller awaits the same key.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun load(key: ThumbnailKey): ImageBitmap =
    coalesced(key.key) { source.load(key).toImageBitmap() }

  /** The picture at [address] when the memory cache holds it. */
  fun cachedPicture(address: String): ImageBitmap? = cache[address]

  /**
   * The picture at [address], from the memory cache or decoded by Rust.
   *
   * @throws ImageLoadException when the picture does not load.
   */
  suspend fun loadPicture(address: String): ImageBitmap =
    coalesced(address) { source.loadPicture(address).toImageBitmap() }

  /** The image of the preview [key] when the memory cache holds it. */
  fun cachedPreview(key: PreviewKey): ImageBitmap? = cache[previewCacheKey(key)]

  /**
   * The image of the preview [key], whole: the previews cut from one sprite share one decoded
   * image, and the caller shows its clip.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun loadPreview(key: PreviewKey): ImageBitmap =
    coalesced(previewCacheKey(key)) { source.loadPreview(key).toImageBitmap() }

  private suspend fun coalesced(
    cacheKey: String,
    decode: suspend () -> ImageBitmap,
  ): ImageBitmap {
    cache[cacheKey]?.let {
      return it
    }
    val entry =
      synchronized(lock) {
        cache[cacheKey]?.let {
          return it
        }
        val existing = inFlight[cacheKey]
        if (existing != null) {
          existing.waiters++
          existing
        } else {
          val created = InFlight(waiters = 1)
          inFlight[cacheKey] = created
          created.deferred =
            scope.async(start = CoroutineStart.LAZY) {
              try {
                val image = decode()
                cache.put(cacheKey, image)
                image
              } finally {
                synchronized(lock) {
                  if (inFlight[cacheKey] === created) inFlight.remove(cacheKey)
                }
              }
            }
          created
        }
      }
    try {
      return entry.deferred.await()
    } finally {
      var toCancel: Deferred<ImageBitmap>? = null
      synchronized(lock) {
        entry.waiters--
        if (entry.waiters == 0 && !entry.deferred.isCompleted) {
          if (inFlight[cacheKey] === entry) inFlight.remove(cacheKey)
          toCancel = entry.deferred
        }
      }
      toCancel?.cancel()
    }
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
      level >= TRIM_RUNNING_LOW && level < TRIM_UI_HIDDEN -> cache.trimHalf()
    }
  }
}

private fun previewCacheKey(key: PreviewKey): String = "preview:" + key.url

/** The loader of the application's thumbnails; the application root provides it. */
val LocalThumbnailLoader =
  staticCompositionLocalOf<ThumbnailLoader> { error("no thumbnail loader") }
