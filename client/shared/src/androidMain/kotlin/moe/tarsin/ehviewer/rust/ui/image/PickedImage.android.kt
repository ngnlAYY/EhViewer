package moe.tarsin.ehviewer.rust.ui.image

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import androidx.annotation.RequiresApi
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
      value = withContext(Dispatchers.IO) { context.decodePreview(Uri.parse(address)) }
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
 * The image at [uri], the way up its EXIF data says and at most [PREVIEW_EDGE] pixels on its
 * longest edge; null when it cannot be read. Android 6 reads no EXIF data from a stream, so there
 * the image stays as it is stored.
 */
fun Context.decodePreview(uri: Uri): Bitmap? = runCatching {
  if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) decodeByDecoder(uri) else decodeByFactory(uri)
}
  .getOrNull()

/** [decodePreview] by the decoder that applies the orientation itself. */
@RequiresApi(Build.VERSION_CODES.P)
private fun Context.decodeByDecoder(uri: Uri): Bitmap =
  ImageDecoder.decodeBitmap(ImageDecoder.createSource(contentResolver, uri)) { decoder, info, _ ->
    decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    val longest = maxOf(info.size.width, info.size.height)
    if (longest > PREVIEW_EDGE) {
      decoder.setTargetSize(
        maxOf(1, info.size.width * PREVIEW_EDGE / longest),
        maxOf(1, info.size.height * PREVIEW_EDGE / longest),
      )
    }
  }

/** [decodePreview] for the platforms without that decoder. */
private fun Context.decodeByFactory(uri: Uri): Bitmap? {
  val bounds =
    BitmapFactory.Options().apply {
      inJustDecodeBounds = true
      contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, this) }
    }
  var sample = 1
  while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= PREVIEW_EDGE) sample *= 2
  val options = BitmapFactory.Options().apply { inSampleSize = sample }
  val stored =
    contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
      ?: return null
  val matrix = orientation(uri)
  val scale = minOf(1f, PREVIEW_EDGE.toFloat() / maxOf(stored.width, stored.height))
  matrix.preScale(scale, scale)
  return Bitmap.createBitmap(stored, 0, 0, stored.width, stored.height, matrix, true)
}

/** How the stored pixels of the image at [uri] are turned and mirrored to be shown. */
private fun Context.orientation(uri: Uri): Matrix {
  val stored =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
      contentResolver.openInputStream(uri)?.use {
        ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, 0)
      }
    } else {
      null
    }
  val degrees =
    when (stored) {
      ExifInterface.ORIENTATION_ROTATE_90,
      ExifInterface.ORIENTATION_TRANSPOSE -> 90f
      ExifInterface.ORIENTATION_ROTATE_180,
      ExifInterface.ORIENTATION_FLIP_VERTICAL -> 180f
      ExifInterface.ORIENTATION_ROTATE_270,
      ExifInterface.ORIENTATION_TRANSVERSE -> 270f
      else -> 0f
    }
  val mirrored =
    stored == ExifInterface.ORIENTATION_FLIP_HORIZONTAL ||
      stored == ExifInterface.ORIENTATION_FLIP_VERTICAL ||
      stored == ExifInterface.ORIENTATION_TRANSPOSE ||
      stored == ExifInterface.ORIENTATION_TRANSVERSE
  return Matrix().apply {
    postRotate(degrees)
    if (mirrored) postScale(-1f, 1f)
  }
}
