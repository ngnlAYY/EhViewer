package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import uniffi.ehviewer.DecodedImage

/** The pixels of this image, or [rowCount] rows starting at [topRow], as an [ImageBitmap]. */
internal expect fun DecodedImage.toImageBitmap(
  topRow: Int = 0,
  rowCount: Int = height.toInt(),
): ImageBitmap
