package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap

/** Whether the platform keeps the pixels of the reader's still pages. */
internal expect val keepsPages: Boolean

/**
 * The [width] by [rows] pixels at [address] in the memory of the process, four premultiplied RGBA
 * bytes each, as a bitmap of the platform, which lives in the graphics memory when [hardware] is
 * set and the platform has such bitmaps. The bytes are read before the call returns.
 */
internal expect fun pixelImage(
  address: ULong,
  width: Int,
  rows: Int,
  hardware: Boolean,
): ImageBitmap

/** The [width] by [height] pixels at [address] as strips of at most [rows] rows, top to bottom. */
internal fun pixelTiles(
  address: ULong,
  width: Int,
  height: Int,
  hardware: Boolean,
  rows: Int,
): List<ImageBitmap> {
  val stride = width.toULong() * 4u
  val tiles = ArrayList<ImageBitmap>()
  var top = 0
  while (top < height) {
    val count = minOf(rows, height - top)
    tiles += pixelImage(address + top.toULong() * stride, width, count, hardware)
    top += count
  }
  return tiles
}
