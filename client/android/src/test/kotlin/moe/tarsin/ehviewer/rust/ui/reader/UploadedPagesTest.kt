package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import com.sun.jna.Memory
import com.sun.jna.Pointer
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.PageSize

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class UploadedPagesTest {
  /** The gray level of the opaque pixels of row [row]. */
  private fun gray(row: Int) = 10 + 40 * row

  /** Native memory with [height] rows of [width] opaque pixels, each row in its own gray. */
  private fun pixels(width: Int, height: Int): Memory {
    val memory = Memory(width * height * 4L)
    for (row in 0 until height) {
      for (column in 0 until width) {
        val at = (row * width + column) * 4L
        repeat(3) { memory.setByte(at + it, gray(row).toByte()) }
        memory.setByte(at + 3, -1)
      }
    }
    return memory
  }

  private fun Memory.address() = Pointer.nativeValue(this).toULong()

  /** The colors [this] page draws at its own size, row by row. */
  private fun PageBitmap.drawn(): List<Int> {
    val target = ImageBitmap(width, height)
    val size = Size(width.toFloat(), height.toFloat())
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(target), size) { draw(null) }
    return IntArray(width * height).also { target.readPixels(it) }.toList()
  }

  private fun rows(width: Int, height: Int) =
    List(width * height) { pixel ->
      val level = gray(pixel / width)
      (0xFF shl 24) or (level shl 16) or (level shl 8) or level
    }

  @Test
  fun aPageIsCopiedIntoStripsThatOutliveThePixelsAndIsKeptUntilItIsDiscarded() {
    val pages = UploadedPages(rows = 2)
    val memory = pixels(3, 5)
    assertTrue(pages.upload(7uL, 3u, 5u, PageSize(3u, 5u), memory.address(), hardware = false))
    // Rust frees the pixels once the call returns.
    memory.clear()
    val page = assertNotNull(pages[7uL])
    assertEquals(3 to 5, page.width to page.height)
    assertEquals(rows(3, 5), page.drawn())
    assertNull(pages[8uL])

    pages.discard(7uL)
    assertNull(pages[7uL])
    // A viewer that still holds the page draws it.
    assertEquals(rows(3, 5), page.drawn())
  }

  @Test
  fun aPageWithFewerPixelsThanItsLayoutCoversTheLayoutExactly() {
    val pages = UploadedPages(rows = 2)
    assertTrue(pages.upload(5uL, 3u, 5u, PageSize(6u, 10u), pixels(3, 5).address(), false))
    val page = assertNotNull(pages[5uL])
    assertEquals(6 to 10, page.width to page.height)
    assertEquals(3, page.pixelWidth)
    val drawn = page.drawn()
    // Every pixel is painted, from the first row's gray at the top to the last row's at the bottom.
    assertTrue(drawn.none { it == 0 })
    assertEquals(rows(3, 1).first(), drawn.first())
    assertEquals(rows(3, 5).last(), drawn.last())
  }

  @Test
  fun aPageForTheGraphicsMemoryIsKeptAtItsSize() {
    val pages = UploadedPages()
    assertTrue(pages.upload(1uL, 2u, 2u, PageSize(2u, 2u), pixels(2, 2).address(), hardware = true))
    val page = assertNotNull(pages[1uL])
    assertEquals(2 to 2, page.width to page.height)
  }

  @Test
  fun aPageWhoseStripsCannotBeMadeStaysWithRust() {
    val pages = UploadedPages()
    assertFalse(
      pages.upload(
        3uL,
        UInt.MAX_VALUE,
        1u,
        PageSize(UInt.MAX_VALUE, 1u),
        pixels(1, 1).address(),
        hardware = false,
      )
    )
    assertNull(pages[3uL])
  }
}
