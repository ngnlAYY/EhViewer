package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.ImageInfo
import uniffi.ehviewer.DecodedImage

internal actual fun DecodedImage.toImageBitmap(): ImageBitmap {
  val info = ImageInfo(width.toInt(), height.toInt(), ColorType.RGBA_8888, ColorAlphaType.PREMUL)
  val bitmap = Bitmap()
  bitmap.installPixels(info, rgba, info.minRowBytes)
  return bitmap.asComposeImageBitmap()
}
