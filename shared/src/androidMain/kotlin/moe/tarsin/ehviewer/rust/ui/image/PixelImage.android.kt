package moe.tarsin.ehviewer.rust.ui.image

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.nio.ByteBuffer
import uniffi.ehviewer.DecodedImage

internal actual fun DecodedImage.toImageBitmap(): ImageBitmap {
  val bitmap = Bitmap.createBitmap(width.toInt(), height.toInt(), Bitmap.Config.ARGB_8888)
  bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(rgba))
  return bitmap.asImageBitmap()
}
