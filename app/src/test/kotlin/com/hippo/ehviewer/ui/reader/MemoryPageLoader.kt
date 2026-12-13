package com.hippo.ehviewer.ui.reader

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import com.hippo.ehviewer.gallery.PageLoader
import com.hippo.ehviewer.image.byteBufferSource
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import kotlinx.coroutines.CoroutineScope
import okio.Path

/**
 * A reader's pages without the site or an archive: each page is a generated image of one color,
 * decoded from memory. Saving a page only asks [saved].
 */
internal class MemoryPageLoader(
  scope: CoroutineScope,
  private val colors: List<Int> = PAGES,
  private val saved: (index: Int, file: Path) -> Boolean = { _, _ -> false },
) : PageLoader(scope, null, 0, colors.size) {
  override val title = "Reader"

  override fun getImageExtension(index: Int) = "png"

  override fun save(index: Int, file: Path) = saved(index, file)

  override fun openSource(index: Int) =
    png(colors[index]).let { bytes ->
      byteBufferSource(
        ByteBuffer.allocateDirect(bytes.size).apply {
          put(bytes)
          flip()
        }
      ) {}
    }

  override fun prefetchPages(pages: List<Int>, bounds: IntRange) = Unit

  override fun onRequest(index: Int, force: Boolean, orgImg: Boolean) {
    notifySourceReady(index)
  }

  companion object {
    private const val PAGE_WIDTH = 300
    private const val PAGE_HEIGHT = 400

    /** Three pages: red, green and blue. */
    val PAGES =
      listOf(
        Color.rgb(0xC6, 0x28, 0x28),
        Color.rgb(0x2E, 0x7D, 0x32),
        Color.rgb(0x15, 0x65, 0xC0),
      )

    private fun png(color: Int): ByteArray {
      val bitmap = Bitmap.createBitmap(PAGE_WIDTH, PAGE_HEIGHT, Bitmap.Config.ARGB_8888)
      Canvas(bitmap).drawColor(color)
      return ByteArrayOutputStream()
        .also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        .toByteArray()
    }
  }
}
