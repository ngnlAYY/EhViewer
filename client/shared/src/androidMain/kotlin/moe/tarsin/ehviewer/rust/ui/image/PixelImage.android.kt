package moe.tarsin.ehviewer.rust.ui.image

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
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
