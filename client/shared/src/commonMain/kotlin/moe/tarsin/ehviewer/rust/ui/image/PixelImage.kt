package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import uniffi.ehviewer.DecodedImage

/**
 * The [width] by [height] pixels at [address] in the memory of the process, four bytes each in the
 * order of [DecodedImage.rgba], as strips of at most [rows] rows, top to bottom. A strip lives in
 * the graphics memory when [hardware] is set and the platform has such bitmaps. The bytes are read
 * before the call returns. Null on a platform that keeps no pages.
 */
internal expect fun uploadedTiles(
  address: ULong,
  width: Int,
  height: Int,
  hardware: Boolean,
  rows: Int,
): List<ImageBitmap>?

/** The pixels of this image, or [rowCount] rows starting at [topRow], as an [ImageBitmap]. */
internal expect fun DecodedImage.toImageBitmap(
  topRow: Int = 0,
  rowCount: Int = height.toInt(),
): ImageBitmap
