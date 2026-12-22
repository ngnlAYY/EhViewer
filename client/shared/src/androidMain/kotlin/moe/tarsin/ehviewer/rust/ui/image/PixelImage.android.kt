package moe.tarsin.ehviewer.rust.ui.image

import android.graphics.Bitmap
import android.os.Build
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.sun.jna.Pointer

internal actual val keepsPages: Boolean = true

internal actual fun pixelImage(
  address: ULong,
  width: Int,
  rows: Int,
  hardware: Boolean,
): ImageBitmap {
  val bitmap = Bitmap.createBitmap(width, rows, Bitmap.Config.ARGB_8888)
  bitmap.copyPixelsFromBuffer(Pointer(address.toLong()).getByteBuffer(0, width.toLong() * 4 * rows))
  return bitmap.resident(hardware).asImageBitmap()
}

/**
 * This bitmap where it is drawn from: its copy in the graphics memory when [hardware] is set and
 * the platform makes one, which frees this bitmap, or this bitmap with its upload to the GPU
 * started. On Android 8 each hardware bitmap holds file descriptors, of which a process has few, so
 * the copies start with Android 9.
 */
private fun Bitmap.resident(hardware: Boolean): Bitmap {
  val supported = hardware && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P
  val copy = if (supported) copy(Bitmap.Config.HARDWARE, false) else null
  if (copy == null) prepareToDraw() else recycle()
  return copy ?: this
}
