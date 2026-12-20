package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import uniffi.ehviewer.ThumbnailKey

/** How long the crossfade into a loaded thumbnail lasts, in milliseconds. */
private const val CROSSFADE_MILLIS = 300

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

/** The test tag of a thumbnail's failure icon. */
const val THUMBNAIL_FAILED_TAG = "thumbnail-failed"

/** The test tag of a loaded thumbnail. */
const val THUMBNAIL_IMAGE_TAG = "thumbnail-image"

/** Where a thumbnail's load stands. */
sealed interface ThumbnailState {
  /** The image loads. */
  data object Loading : ThumbnailState

  /** The image is [image]; [fresh] says it was not in the memory cache, so it fades in. */
  data class Loaded(val image: ImageBitmap, val fresh: Boolean) : ThumbnailState

  /** The image did not load. */
  data object Failed : ThumbnailState
}

/**
 * The state of the thumbnail [key]: the memory cache answers at once, otherwise the loader runs
 * while the caller is in the composition and is cancelled when it leaves, as a list item does when
 * it scrolls off the screen.
 */
@Composable
fun rememberThumbnail(key: ThumbnailKey): State<ThumbnailState> {
  val loader = LocalThumbnailLoader.current
  val cached = remember(key, loader) { loader.cached(key) }
  return produceState<ThumbnailState>(
    initialValue =
      cached?.let { ThumbnailState.Loaded(it, fresh = false) } ?: ThumbnailState.Loading,
    key,
    loader,
  ) {
    if (cached != null) return@produceState
    value =
      try {
        ThumbnailState.Loaded(loader.load(key), fresh = true)
      } catch (cancelled: CancellationException) {
        throw cancelled
      } catch (_: Exception) {
        ThumbnailState.Failed
      }
  }
}

/**
 * The thumbnail [key]: nothing while it loads, the image scaled as [cardScale] says and fading in
 * over 300 ms unless the memory cache had it, and the failure icon when it did not load. [onLoaded]
 * gets the image once it is known, for a grid that shapes its card after it.
 */
@Composable
fun ThumbnailImage(
  key: ThumbnailKey,
  modifier: Modifier = Modifier,
  onLoaded: (ImageBitmap) -> Unit = {},
) {
  val state = rememberThumbnail(key).value
  Box(modifier, contentAlignment = Alignment.Center) {
    when (state) {
      ThumbnailState.Loading -> Unit
      ThumbnailState.Failed ->
        Icon(
          EhIcons.FileImage,
          contentDescription = null,
          modifier = Modifier.size(48.dp).testTag(THUMBNAIL_FAILED_TAG),
          tint = LocalContentColor.current,
        )
      is ThumbnailState.Loaded -> {
        val fade = remember(state) { Animatable(if (state.fresh) 0f else 1f) }
        LaunchedEffect(state) {
          onLoaded(state.image)
          if (state.fresh) fade.animateTo(1f, tween(CROSSFADE_MILLIS))
        }
        Image(
          bitmap = state.image,
          contentDescription = null,
          modifier =
            Modifier.matchParentSize()
              .graphicsLayer { alpha = fade.value }
              .testTag(THUMBNAIL_IMAGE_TAG),
          contentScale = cardScale(state.image.width, state.image.height),
        )
      }
    }
  }
}
