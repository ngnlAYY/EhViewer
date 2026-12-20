package moe.tarsin.ehviewer.rust.ui.image

import android.graphics.Bitmap
import android.os.Build
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.sun.jna.Pointer
import java.nio.ByteBuffer
import uniffi.ehviewer.DecodedImage

internal actual fun DecodedImage.toImageBitmap(topRow: Int, rowCount: Int): ImageBitmap {
  val w = width.toInt()
  val stride = w * 4
  val bitmap = Bitmap.createBitmap(w, rowCount, Bitmap.Config.ARGB_8888)
  bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(rgba, topRow * stride, rowCount * stride))
  // The upload to the GPU starts now instead of during the first frame that draws the bitmap.
  bitmap.prepareToDraw()
  return bitmap.asImageBitmap()
}

internal actual fun uploadedTiles(
  address: ULong,
  width: Int,
  height: Int,
  hardware: Boolean,
  rows: Int,
): List<ImageBitmap>? {
  val pixels = Pointer(address.toLong())
  val stride = width.toLong() * 4
  val tiles = ArrayList<ImageBitmap>()
  var top = 0
  while (top < height) {
    val count = minOf(rows, height - top)
    val strip = Bitmap.createBitmap(width, count, Bitmap.Config.ARGB_8888)
    strip.copyPixelsFromBuffer(pixels.getByteBuffer(top * stride, count * stride))
    tiles += strip.resident(hardware).asImageBitmap()
    top += count
  }
  return tiles
}

/**
 * This bitmap where it is drawn from: its copy in the graphics memory when [hardware] is set and
 * the platform makes one, which frees this bitmap, or this bitmap with its upload to the GPU
 * started.
 */
private fun Bitmap.resident(hardware: Boolean): Bitmap {
  val supported = hardware && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
  val copy = if (supported) copy(Bitmap.Config.HARDWARE, false) else null
  if (copy == null) prepareToDraw() else recycle()
  return copy ?: this
}
