package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import uniffi.ehviewer.ImageFailure
import uniffi.ehviewer.ImageListener
import uniffi.ehviewer.ImageLoaderInterface
import uniffi.ehviewer.ImageTicket
import uniffi.ehviewer.PixelBuffer
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.ThumbnailKey

/** The longest side of a bitmap that lives in the graphics memory: the reader's default limit. */
private const val HARDWARE_EDGE = 16384

/** These pixels as one bitmap; called inside the call that lends them. */
private fun PixelBuffer.toImageBitmap(): ImageBitmap {
  val w = width.toInt()
  val h = height.toInt()
  return pixelImage(address, w, h, hardware = maxOf(w, h) <= HARDWARE_EDGE)
}

/**
 * The images Rust loads, one request per call. A request starts on the default dispatcher, so the
 * caller's thread makes no call into Rust. Rust lends the pixels for the length of its answer, so
 * the bitmap is made there, on the thread of Rust that answers.
 */
internal class RustImageSource(private val loader: ImageLoaderInterface) : ImageSource {
  override suspend fun load(key: ThumbnailKey): ImageBitmap = requested { listener ->
    loader.request(key, listener)
  }

  override suspend fun loadPicture(address: String): ImageBitmap = requested { listener ->
    loader.requestPicture(address, listener)
  }

  override suspend fun loadPreview(key: PreviewKey): ImageBitmap = requested { listener ->
    loader.requestPreview(key, listener)
  }

  private suspend fun requested(start: (ImageListener) -> ImageTicket): ImageBitmap =
    withContext(Dispatchers.Default) {
      suspendCancellableCoroutine { continuation: CancellableContinuation<ImageBitmap> ->
        val ticket =
          start(
            object : ImageListener {
              override fun loaded(pixels: PixelBuffer) {
                val image =
                  try {
                    pixels.toImageBitmap()
                  } catch (failure: Throwable) {
                    continuation.resumeWithException(ImageLoadException(failure.toString()))
                    return
                  }
                continuation.resume(image)
              }

              override fun failed(failure: ImageFailure) =
                continuation.resumeWithException(
                  ImageLoadException(
                    when (failure) {
                      ImageFailure.Unavailable -> "unavailable"
                      is ImageFailure.Failed -> failure.message
                    }
                  )
                )
            }
          )
        continuation.invokeOnCancellation { ticket.cancel() }
      }
    }

  override fun prefetch(keys: List<ThumbnailKey>) = loader.prefetch(keys)

  override fun prefetchPreviews(keys: List<PreviewKey>) = loader.prefetchPreviews(keys)

  override val memoryBudget: Long
    get() = loader.memoryBudget().toLong()
}
