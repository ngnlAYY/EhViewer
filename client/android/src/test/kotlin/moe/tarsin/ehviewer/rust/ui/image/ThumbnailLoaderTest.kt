package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeKey
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.PreviewClip
import uniffi.ehviewer.PreviewKey

/** The memory cache of decoded thumbnails and the loader over it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35])
class ThumbnailLoaderTest {
  private val bytes = 10 * 10 * 4L

  @Test
  fun theCacheDropsTheLeastRecentlyUsedImageOverItsBudget() {
    val cache = ImageCache(2 * bytes)
    cache.put("a", ImageBitmap(10, 10))
    cache.put("b", ImageBitmap(10, 10))
    assertNotNull(cache["a"])
    cache.put("c", ImageBitmap(10, 10))
    assertNull(cache["b"])
    assertNotNull(cache["a"])
    assertEquals(2 * bytes, cache.size)
  }

  @Test
  fun anImageLargerThanTheWholeCacheIsNotKept() {
    val cache = ImageCache(bytes)
    cache.put("big", ImageBitmap(20, 20))
    assertNull(cache["big"])
    assertEquals(0L, cache.size)
  }

  @Test
  fun aKeyPutAgainReplacesItsImageAndClearEmptiesTheCache() {
    val cache = ImageCache(4 * bytes)
    cache.put("a", ImageBitmap(10, 10))
    cache.put("a", ImageBitmap(10, 10))
    assertEquals(bytes, cache.size)
    cache.clear()
    assertEquals(0L, cache.size)
    assertNull(cache["a"])
  }

  @Test
  fun aLoadedImageComesFromTheMemoryTheSecondTime() = runBlocking {
    val images = FakeImages()
    val loader = ThumbnailLoader(images)
    val first = loader.load(fakeKey(1))
    assertEquals(first, loader.load(fakeKey(1)))
    assertEquals(listOf(fakeKey(1).key), images.loads)
    assertEquals(first, loader.cached(fakeKey(1)))
  }

  @Test
  fun memoryPressureTrimsTheCacheByItsLevel() = runBlocking {
    val images = FakeImages()
    val loader = ThumbnailLoader(images)
    for (index in 1..4) loader.load(fakeKey(index))
    loader.trimMemory(15)
    assertNull(loader.cached(fakeKey(1)))
    assertNotNull(loader.cached(fakeKey(4)))
    loader.trimMemory(20)
    assertNotNull(loader.cached(fakeKey(4)))
    loader.trimMemory(40)
    assertNull(loader.cached(fakeKey(4)))
    assertEquals(listOf(15, 20, 40), images.trims)
  }

  @Test
  fun thePreviewsOfOneSpriteShareOneDecodedImageAndTheDiskWarmUpPassesOn() = runBlocking {
    val images = FakeImages()
    val loader = ThumbnailLoader(images)
    val first = PreviewKey("https://previews.test/sprite.jpg", PreviewClip(0, 20, 30))
    val second = PreviewKey("https://previews.test/sprite.jpg", PreviewClip(20, 20, 30))
    assertNull(loader.cachedPreview(first))
    val image = loader.loadPreview(first)
    assertEquals(image, loader.loadPreview(second))
    assertEquals(image, loader.cachedPreview(second))
    assertEquals(listOf("https://previews.test/sprite.jpg"), images.previewLoads)
    loader.prefetchPreviews(listOf(first, second))
    assertEquals(listOf(listOf(first, second)), images.previewPrefetches)
  }

  @Test
  fun concurrentLoadsForTheSameSpriteCoalesceAndSurviveOneWaiterCancelling() = runBlocking {
    val images = FakeImages()
    val gate = CompletableDeferred<Unit>()
    images.gate = gate
    val loader = ThumbnailLoader(images)
    val first = PreviewKey("https://previews.test/sprite.jpg", PreviewClip(0, 20, 30))
    val second = PreviewKey("https://previews.test/sprite.jpg", PreviewClip(20, 20, 30))
    val a = async { loader.loadPreview(first) }
    val b = async { loader.loadPreview(second) }
    yield()
    a.cancelAndJoin()
    gate.complete(Unit)
    val result = b.await()
    assertEquals(result, loader.cachedPreview(first))
    assertEquals(listOf("https://previews.test/sprite.jpg"), images.previewLoads)
  }

  @Test
  fun cancellingAllWaitersCancelsInFlightSoLaterLoadRetries() = runBlocking {
    val images = FakeImages()
    val gate = CompletableDeferred<Unit>()
    images.gate = gate
    val loader = ThumbnailLoader(images)
    val key = fakeKey(12)
    val a = async { loader.load(key) }
    val b = async { loader.load(key) }
    yield()
    a.cancelAndJoin()
    b.cancelAndJoin()
    assertNull(loader.cached(key))
    images.gate = null
    val loaded = loader.load(key)
    assertEquals(loaded, loader.cached(key))
    assertEquals(listOf(key.key, key.key), images.loads)
  }

  @Test
  fun failedLoadClearsInFlightSoLaterCallRetries() = runBlocking {
    val images = FakeImages()
    val key = fakeKey(9)
    images.failing = setOf(key.key)
    val loader = ThumbnailLoader(images)
    assertFailsWith<Exception> { loader.load(key) }
    images.failing = emptySet()
    val loaded = loader.load(key)
    assertEquals(loaded, loader.cached(key))
    assertEquals(listOf(key.key, key.key), images.loads)
  }

  @Test
  fun concurrentLoadsForThumbnailAndPictureDeduplicateInFlightWork() = runBlocking {
    val images = FakeImages()
    val gate = CompletableDeferred<Unit>()
    images.gate = gate
    val loader = ThumbnailLoader(images)
    val key = fakeKey(21)
    val t1 = async { loader.load(key) }
    val t2 = async { loader.load(key) }
    yield()
    gate.complete(Unit)
    assertEquals(t1.await(), t2.await())
    assertEquals(listOf(key.key), images.loads)

    val p1 = async { loader.loadPicture("https://pics.test/avatar.png") }
    val p2 = async { loader.loadPicture("https://pics.test/avatar.png") }
    assertEquals(p1.await(), p2.await())
    assertEquals(listOf("https://pics.test/avatar.png"), images.pictures)
    assertEquals(p1.await(), loader.cachedPicture("https://pics.test/avatar.png"))
  }

  @Test
  fun trimMemoryRunningLowDropsHalfAndBackgroundClearsAll() = runBlocking {
    val images = FakeImages()
    val loader = ThumbnailLoader(images)
    for (index in 1..4) loader.load(fakeKey(index))
    loader.trimMemory(10)
    assertNull(loader.cached(fakeKey(1)))
    assertNull(loader.cached(fakeKey(2)))
    assertNotNull(loader.cached(fakeKey(3)))
    assertNotNull(loader.cached(fakeKey(4)))
    loader.trimMemory(40)
    assertNull(loader.cached(fakeKey(3)))
    assertNull(loader.cached(fakeKey(4)))
    assertEquals(listOf(10, 40), images.trims)
  }
}
