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

// Trim levels of Android's ComponentCallbacks2.
private const val TRIM_UI_HIDDEN = 20

private const val TRIM_BACKGROUND = 40

private const val TRIM_RUNNING_LOW = 10

/**
 * The loader of thumbnails, pictures and previews over the [ImageSource], with a memory cache of
 * the size the source allows. Concurrent requests for one cache key share one decode.
 */
class ThumbnailLoader(private val source: ImageSource) {
  private class InFlight {
    var waiters = 0
    lateinit var deferred: Deferred<ImageBitmap>
  }

  private val lock = SynchronizedObject()
  private val inFlight = HashMap<String, InFlight>()
  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
  private val cache by lazy { ImageCache(source.memoryBudget) }

  fun cached(key: ThumbnailKey): ImageBitmap? = cache[key.key]

  /**
   * Cancelling the caller cancels the request when no other caller awaits the same key.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun load(key: ThumbnailKey): ImageBitmap = coalesced(key.key) { source.load(key) }

  fun cachedPicture(address: String): ImageBitmap? = cache[address]

  /** @throws ImageLoadException when the picture does not load. */
  suspend fun loadPicture(address: String): ImageBitmap =
    coalesced(address) { source.loadPicture(address) }

  fun cachedPreview(key: PreviewKey): ImageBitmap? = cache[previewCacheKey(key)]

  /**
   * The image of the preview [key], whole: the previews cut from one sprite share one decoded
   * image, and the caller shows its clip.
   *
   * @throws ImageLoadException when the image does not load.
   */
  suspend fun loadPreview(key: PreviewKey): ImageBitmap =
    coalesced(previewCacheKey(key)) { source.loadPreview(key) }

  private suspend fun coalesced(
    cacheKey: String,
    decode: suspend () -> ImageBitmap,
  ): ImageBitmap {
    val entry =
      synchronized(lock) {
        cache[cacheKey]?.let {
          return it
        }
        inFlight.getOrPut(cacheKey) { request(cacheKey, decode) }.also { it.waiters++ }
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

  /**
   * A decode of [cacheKey] that starts when it is first awaited and leaves [inFlight] as it ends.
   */
  private fun request(cacheKey: String, decode: suspend () -> ImageBitmap): InFlight {
    val created = InFlight()
    created.deferred =
      scope.async(start = CoroutineStart.LAZY) {
        try {
          val image = decode()
          cache.put(cacheKey, image)
          image
        } finally {
          synchronized(lock) { if (inFlight[cacheKey] === created) inFlight.remove(cacheKey) }
        }
      }
    return created
  }

  fun prefetch(keys: List<ThumbnailKey>) = source.prefetch(keys)

  fun prefetchPreviews(keys: List<PreviewKey>) = source.prefetchPreviews(keys)

  fun trimMemory(level: Int) {
    when {
      level >= TRIM_BACKGROUND -> cache.clear()
      level >= TRIM_RUNNING_LOW && level < TRIM_UI_HIDDEN -> cache.trimHalf()
    }
  }
}

private fun previewCacheKey(key: PreviewKey): String = "preview:" + key.url

val LocalThumbnailLoader =
  staticCompositionLocalOf<ThumbnailLoader> { error("no thumbnail loader") }
