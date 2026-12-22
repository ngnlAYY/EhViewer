package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import kotlinx.cinterop.ByteVar
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.readBytes
import kotlinx.cinterop.toCPointer
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.ImageInfo

internal actual val keepsPages: Boolean = false

@OptIn(ExperimentalForeignApi::class)
internal actual fun pixelImage(
  address: ULong,
  width: Int,
  rows: Int,
  hardware: Boolean,
): ImageBitmap {
  val info = ImageInfo(width, rows, ColorType.RGBA_8888, ColorAlphaType.PREMUL)
  val bytes = checkNotNull(address.toLong().toCPointer<ByteVar>()).readBytes(width * 4 * rows)
  val bitmap = Bitmap()
  bitmap.installPixels(info, bytes, info.minRowBytes)
  return bitmap.asComposeImageBitmap()
}
