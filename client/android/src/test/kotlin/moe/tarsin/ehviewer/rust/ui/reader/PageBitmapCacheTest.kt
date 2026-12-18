package moe.tarsin.ehviewer.rust.ui.reader

import kotlin.test.assertNull
import kotlin.test.assertSame
import org.junit.Test

/** The converted page bitmaps the reader keeps: the bound, the order of use and the keys. */
class PageBitmapCacheTest {
  private fun bitmap(pixels: Int) = PageBitmap(pixels, 1, emptyList())

  @Test
  fun theBitmapUsedLongestAgoLeavesWhenTheCacheIsFull() {
    // Room for two bitmaps of ten pixels.
    val cache = PageBitmapCache(maxBytes = 80)
    val first = bitmap(10)
    val second = bitmap(10)
    val third = bitmap(10)
    cache.put(0, 1u, first)
    cache.put(1, 1u, second)
    assertSame(first, cache[0, 1u])
    cache.put(2, 1u, third)
    assertNull(cache[1, 1u])
    assertSame(first, cache[0, 1u])
    assertSame(third, cache[2, 1u])
  }

  @Test
  fun aBitmapLargerThanTheCacheIsNotKeptAndTakesThePlaceOfTheOneItReplaces() {
    val cache = PageBitmapCache(maxBytes = 80)
    cache.put(0, 1u, bitmap(10))
    cache.put(0, 1u, bitmap(30))
    assertNull(cache[0, 1u])
    assertNull(cache.latest(0))
  }

  @Test
  fun aPageHasItsBitmapUsedLastWhateverImageItCameFrom() {
    val cache = PageBitmapCache(maxBytes = 80)
    val older = bitmap(5)
    val newer = bitmap(5)
    cache.put(0, 1u, older)
    cache.put(0, 2u, newer)
    assertSame(newer, cache.latest(0))
    assertSame(older, cache[0, 1u])
    assertSame(older, cache.latest(0))
    assertNull(cache.latest(1))
    assertNull(cache[0, 3u])
  }
}
