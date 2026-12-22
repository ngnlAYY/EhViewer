package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.layout.ContentScale
import uniffi.ehviewer.ThumbnailKey

/** The narrowest picture, as its width over its height, that a card crops to fill itself. */
private const val CROP_RATIO_MIN = 0.5f

/** The widest picture, as its width over its height, that a card crops to fill itself. */
private const val CROP_RATIO_MAX = 0.8f

/**
 * How a card shows a picture of [width] by [height] pixels: cropped to fill the card when the
 * picture is about as upright as the card, and whole otherwise, so a wide or a long picture keeps
 * its sides.
 */
fun cardScale(width: Int, height: Int): ContentScale =
  if (width.toFloat() / height in CROP_RATIO_MIN..CROP_RATIO_MAX) ContentScale.Crop
  else ContentScale.Fit

/**
 * The thumbnail [key]: nothing while it loads, the image scaled as [cardScale] says and fading in
 * over 300 ms unless the memory cache had it, and the failure icon when it did not load. [onLoaded]
 * gets the image once it is known, for a grid that shapes its card after it.
 */
@Composable
fun ThumbnailImage(
  key: ThumbnailKey,
  modifier: Modifier = Modifier,
  onLoaded: ((ImageBitmap) -> Unit)? = null,
) {
  val loader = LocalThumbnailLoader.current
  val state = rememberImageLoad(loader, key, { loader.cached(key) }, { loader.load(key) })
  ImageBox(state, modifier) { loaded ->
    if (onLoaded != null) {
      DisposableEffect(loaded) {
        onLoaded(loaded.image)
        onDispose {}
      }
    }
    FadingImage(
      loaded,
      remember(loaded.image) { BitmapPainter(loaded.image) },
      cardScale(loaded.image.width, loaded.image.height),
    )
  }
}
