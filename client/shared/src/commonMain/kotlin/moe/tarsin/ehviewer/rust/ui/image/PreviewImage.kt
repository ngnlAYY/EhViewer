package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import uniffi.ehviewer.PreviewKey

/**
 * The state of the preview [key], as [ThumbnailImage] loads a thumbnail; a new [attempt] loads it
 * again.
 */
@Composable
fun rememberPreview(key: PreviewKey, attempt: Int = 0): ThumbnailState {
  val loader = LocalThumbnailLoader.current
  return rememberImageLoad(
    loader,
    key.url,
    { loader.cachedPreview(key) },
    { loader.loadPreview(key) },
    attempt,
    clears = true,
  )
}

/**
 * The preview [key] in [state]: the picture in the cell of the sprite its clip names, or the whole
 * image, scaled as [cardScale] says and fading in like a thumbnail does, or the failure icon.
 */
@Composable
fun PreviewImage(key: PreviewKey, state: ThumbnailState, modifier: Modifier = Modifier) {
  ImageBox(state, modifier) { loaded ->
    FadingImage(
      loaded,
      remember(loaded.image, key.clip) { clipped(loaded.image, key) },
      previewScale(loaded.image, key),
    )
  }
}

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
