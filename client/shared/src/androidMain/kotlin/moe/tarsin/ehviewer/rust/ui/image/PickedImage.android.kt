package moe.tarsin.ehviewer.rust.ui.image

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The test tag of a picked image that was read. */
const val PICKED_IMAGE_TAG = "picked-image"

/** The longest edge, in pixels, the preview of a picked image is decoded to. */
private const val PREVIEW_EDGE = 1024

@Composable
actual fun PickedImage(address: String, modifier: Modifier) {
  val context = LocalContext.current
  val bitmap by
    produceState<Bitmap?>(null, address) {
      value = withContext(Dispatchers.IO) { context.decode(Uri.parse(address)) }
    }
  bitmap?.let {
    Image(
      bitmap = it.asImageBitmap(),
      contentDescription = null,
      modifier = modifier.testTag(PICKED_IMAGE_TAG),
      contentScale = ContentScale.Fit,
    )
  }
}

/**
 * The image at [uri] decoded to at most [PREVIEW_EDGE] pixels on its longest edge; null when it
 * cannot be read.
 */
private fun Context.decode(uri: Uri): Bitmap? = runCatching {
  val bounds =
    BitmapFactory.Options().apply {
      inJustDecodeBounds = true
      contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, this) }
    }
  var sample = 1
  while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= PREVIEW_EDGE) sample *= 2
  val options = BitmapFactory.Options().apply { inSampleSize = sample }
  contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
}
  .getOrNull()
