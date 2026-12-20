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
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import uniffi.ehviewer.PreviewKey

/**
 * The state of the preview [key], as [rememberThumbnail] does for a thumbnail; a new [attempt]
 * loads it again.
 */
@Composable
fun rememberPreview(key: PreviewKey, attempt: Int = 0): State<ThumbnailState> {
  val loader = LocalThumbnailLoader.current
  val cached = remember(key.url, loader) { loader.cachedPreview(key) }
  return produceState<ThumbnailState>(
    initialValue =
      cached?.let { ThumbnailState.Loaded(it, fresh = false) } ?: ThumbnailState.Loading,
    key.url,
    loader,
    attempt,
  ) {
    if (cached != null && attempt == 0) return@produceState
    value = ThumbnailState.Loading
    value =
      try {
        ThumbnailState.Loaded(loader.loadPreview(key), fresh = true)
      } catch (cancelled: CancellationException) {
        throw cancelled
      } catch (_: Exception) {
        ThumbnailState.Failed
      }
  }
}

/**
 * The preview [key] in [state]: the picture in the cell of the sprite its clip names, or the whole
 * image, scaled as [cardScale] says and fading in like a thumbnail does, or the failure icon.
 */
@Composable
fun PreviewImage(key: PreviewKey, state: ThumbnailState, modifier: Modifier = Modifier) {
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
        LaunchedEffect(state) { if (state.fresh) fade.animateTo(1f, tween(PREVIEW_FADE_MILLIS)) }
        val painter = remember(state.image, key.clip) { clipped(state.image, key) }
        Image(
          painter = painter,
          contentDescription = null,
          modifier =
            Modifier.matchParentSize()
              .graphicsLayer { alpha = fade.value }
              .testTag(THUMBNAIL_IMAGE_TAG),
          contentScale = previewScale(state.image, key),
        )
      }
    }
  }
}

private const val PREVIEW_FADE_MILLIS = 300

/** How a card shows the preview [key] of [image]: by the shape of its cell, or of the image. */
private fun previewScale(image: ImageBitmap, key: PreviewKey): ContentScale =
  key.clip?.let { cardScale(it.width, it.height) } ?: cardScale(image.width, image.height)

/** The picture of the preview [key] in [image]: its cell without the last column and row. */
private fun clipped(image: ImageBitmap, key: PreviewKey): BitmapPainter {
  val clip = key.clip ?: return BitmapPainter(image)
  val x = clip.x.coerceIn(0, image.width - 1)
  return BitmapPainter(
    image,
    srcOffset = IntOffset(x, 0),
    srcSize =
      IntSize(
        (clip.width - 1).coerceIn(1, image.width - x),
        (clip.height - 1).coerceIn(1, image.height),
      ),
  )
}
