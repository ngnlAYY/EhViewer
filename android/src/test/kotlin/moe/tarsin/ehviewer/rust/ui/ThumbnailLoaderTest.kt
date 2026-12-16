package moe.tarsin.ehviewer.rust.ui

import androidx.compose.ui.graphics.ImageBitmap
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.runBlocking
import moe.tarsin.ehviewer.rust.ui.image.ImageCache
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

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
}
