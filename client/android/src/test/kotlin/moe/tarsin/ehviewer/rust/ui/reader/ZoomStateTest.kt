package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.junit.Test

class ZoomStateTest {
  private val viewport = Size(400f, 800f)

  private fun state(content: Size, horizontal: Float = 0f, vertical: Float = 1f) =
    ZoomState(maxScale = 5f).also {
      it.resize(viewport)
      it.place(content, horizontal, vertical)
    }

  @Test
  fun contentThatFitsStaysCenteredAndHasNothingToPan() {
    val zoom = state(Size(400f, 600f))
    assertEquals(Offset.Zero, zoom.offset)
    assertEquals(0f, zoom.remainingLeft)
    assertEquals(0f, zoom.remainingRight)
    assertEquals(Offset.Zero, zoom.transform(Offset.Zero, Offset(30f, 30f), 1f))
  }

  @Test
  fun contentThatOverflowsStartsAlignedToTheChosenSide() {
    val left = state(Size(1000f, 800f), horizontal = 1f)
    assertEquals(300f, left.offset.x)
    assertEquals(600f, left.remainingRight)
    assertEquals(0f, left.remainingLeft)
    val right = state(Size(1000f, 800f), horizontal = -1f)
    assertEquals(-300f, right.offset.x)
    assertEquals(600f, right.remainingLeft)
    val tall = state(Size(400f, 1600f), vertical = 1f)
    assertEquals(400f, tall.offset.y)
    val bottom = state(Size(400f, 1600f), vertical = -1f)
    assertEquals(-400f, bottom.offset.y)
  }

  @Test
  fun zoomingKeepsThePointUnderTheFingerAndStaysWithinTheContent() {
    val zoom = state(Size(400f, 800f))
    zoom.transform(Offset(100f, 0f), Offset.Zero, 2f)
    assertEquals(2f, zoom.scale)
    assertEquals(-100f, zoom.offset.x)
    zoom.transform(Offset.Zero, Offset(500f, 0f), 1f)
    assertEquals(200f, zoom.offset.x)
    zoom.transform(Offset.Zero, Offset.Zero, 100f)
    assertEquals(5f, zoom.scale)
    zoom.transform(Offset.Zero, Offset.Zero, 0.001f)
    assertEquals(1f, zoom.scale)
    assertEquals(Offset.Zero, zoom.offset)
  }

  @Test
  fun theZoomFractionRunsFromScaleOneToTheMaximum() {
    val zoom = ZoomState(maxScale = 5f)
    assertNull(zoom.fraction)
    assertNull(zoom.remainingLeft)
    assertNull(zoom.remainingRight)
    zoom.resize(viewport)
    zoom.place(Size(400f, 800f), 0f, 1f)
    assertEquals(0f, zoom.fraction)
    zoom.zoomTo(3f)
    assertEquals(0.5f, zoom.fraction)
    zoom.reset()
    assertEquals(1f, zoom.scale)
  }

  @Test
  fun panningMovesTheContentWithinItsEdges() {
    val zoom = state(Size(1000f, 800f), horizontal = 1f)
    zoom.panBy(Offset(-400f, 0f))
    assertEquals(-100f, zoom.offset.x)
    zoom.panBy(Offset(-900f, 0f))
    assertEquals(-300f, zoom.offset.x)
    assertEquals(0f, zoom.remainingRight)
    assertEquals(600f, zoom.remainingLeft)
  }

  @Test
  fun aNewViewportClampsTheOffsetAndANewContentRealigns() {
    val zoom = state(Size(1000f, 800f), horizontal = 1f)
    zoom.resize(Size(800f, 800f))
    assertEquals(100f, zoom.offset.x)
    assertNotNull(zoom.fraction)
    zoom.place(Size(1000f, 800f), 1f, 1f)
    assertEquals(100f, zoom.offset.x)
    zoom.place(Size(500f, 800f), 1f, 1f)
    assertEquals(0f, zoom.offset.x)
  }

  @Test
  fun theScaleTypesFillTheViewerAsTheSettingsSay() {
    val source = Size(300f, 400f)
    val target = Size(600f, 600f)
    assertEquals(1.5f, scaleFactor(1, source, target))
    assertEquals(2f, scaleFactor(2, source, target))
    assertEquals(2f, scaleFactor(3, source, target))
    assertEquals(1.5f, scaleFactor(4, source, target))
    assertEquals(1f, scaleFactor(5, source, target))
    assertEquals(2f, scaleFactor(6, source, target))
    assertEquals(1.5f, scaleFactor(6, Size(400f, 300f), Size(600f, 450f)) / 1f)
    assertEquals(1.5f, scaleFactor(0, source, target))
  }

  @Test
  fun theZoomStartPicksTheSideOfAWidePage() {
    assertEquals(0f, zoomStartAlignment(1, rtl = false, vertical = true))
    assertEquals(-1f, zoomStartAlignment(1, rtl = true, vertical = false))
    assertEquals(1f, zoomStartAlignment(1, rtl = false, vertical = false))
    assertEquals(1f, zoomStartAlignment(2, rtl = true, vertical = false))
    assertEquals(-1f, zoomStartAlignment(3, rtl = false, vertical = false))
    assertEquals(0f, zoomStartAlignment(4, rtl = false, vertical = false))
    assertTrue(zoomStartAlignment(9, rtl = true, vertical = true) == 0f)
  }

  @Test
  fun zoomCacheEvictsLeastRecentlyUsedBeyondMaxSize() {
    val cache = ZoomCache(maxSize = 3)
    val z0 = cache.getOrPut(0) { ZoomState(5f) }
    cache.getOrPut(1) { ZoomState(5f) }
    cache.getOrPut(2) { ZoomState(5f) }
    assertEquals(z0, cache[0])
    cache.getOrPut(3) { ZoomState(5f) }
    assertNull(cache[1])
    assertNotNull(cache[0])
    assertNotNull(cache[2])
    assertNotNull(cache[3])
  }

  @Test
  fun defaultZoomCacheCapsRetainedStatesAtSixteen() {
    val cache = ZoomCache()
    for (index in 0..MAX_ZOOM_STATES) {
      cache.getOrPut(index) { ZoomState(5f) }
    }
    assertNull(cache[0])
    for (index in 1..MAX_ZOOM_STATES) {
      assertNotNull(cache[index])
    }
  }
}
