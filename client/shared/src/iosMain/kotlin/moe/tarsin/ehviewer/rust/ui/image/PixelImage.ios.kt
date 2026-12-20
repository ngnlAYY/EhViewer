package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.ImageInfo
import uniffi.ehviewer.DecodedImage

internal actual fun uploadedTiles(
  address: ULong,
  width: Int,
  height: Int,
  hardware: Boolean,
  rows: Int,
): List<ImageBitmap>? = null

internal actual fun DecodedImage.toImageBitmap(topRow: Int, rowCount: Int): ImageBitmap {
  val w = width.toInt()
  val info = ImageInfo(w, rowCount, ColorType.RGBA_8888, ColorAlphaType.PREMUL)
  val bitmap = Bitmap()
  val bytes =
    if (topRow == 0 && rowCount == height.toInt()) rgba
    else {
      val stride = w * 4
      rgba.copyOfRange(topRow * stride, (topRow + rowCount) * stride)
    }
  bitmap.installPixels(info, bytes, info.minRowBytes)
  return bitmap.asComposeImageBitmap()
}
