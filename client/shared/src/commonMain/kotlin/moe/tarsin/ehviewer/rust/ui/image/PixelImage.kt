package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.graphics.ImageBitmap
import uniffi.ehviewer.DecodedImage

/** The pixels of this image as an [ImageBitmap]. */
internal expect fun DecodedImage.toImageBitmap(): ImageBitmap
