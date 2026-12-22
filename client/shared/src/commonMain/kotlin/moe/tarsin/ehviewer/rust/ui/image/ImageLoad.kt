package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import moe.tarsin.ehviewer.rust.ui.component.EhIcons

/** How long the crossfade into a loaded image lasts, in milliseconds. */
private const val FADE_MILLIS = 300

/** The test tag of a thumbnail's failure icon. */
const val THUMBNAIL_FAILED_TAG = "thumbnail-failed"

/** The test tag of a loaded thumbnail. */
const val THUMBNAIL_IMAGE_TAG = "thumbnail-image"

/** Where an image's load stands. */
sealed interface ThumbnailState {
  /** The image loads. */
  data object Loading : ThumbnailState

  /** The image is [image]; [fresh] says it was not in the memory cache, so it fades in. */
  data class Loaded(val image: ImageBitmap, val fresh: Boolean) : ThumbnailState

  /** The image did not load. */
  data object Failed : ThumbnailState
}

/**
 * The state of the image [key] of [loader]: when [cached] has it, the answer is there at once and
 * no coroutine starts; otherwise [load] runs while the caller is in the composition and is
 * cancelled when it leaves, as a list item does when it scrolls off the screen. A new [attempt]
 * loads again. While the image of a new key loads, the one shown before stays, unless [clears] is
 * set.
 */
@Composable
internal fun rememberImageLoad(
  loader: ThumbnailLoader,
  key: Any,
  cached: () -> ImageBitmap?,
  load: suspend () -> ImageBitmap,
  attempt: Int = 0,
  clears: Boolean = false,
): ThumbnailState {
  val hit = remember(loader, key) { cached()?.let { ThumbnailState.Loaded(it, fresh = false) } }
  val state = remember { mutableStateOf<ThumbnailState>(hit ?: ThumbnailState.Loading) }
  if (hit != null && attempt == 0) {
    SideEffect { state.value = hit }
    return hit
  }
  LaunchedEffect(loader, key, attempt) {
    if (clears) state.value = ThumbnailState.Loading
    state.value =
      try {
        ThumbnailState.Loaded(load(), fresh = true)
      } catch (cancelled: CancellationException) {
        throw cancelled
      } catch (_: Exception) {
        ThumbnailState.Failed
      }
  }
  return state.value
}

/**
 * The box of an image in [state]: nothing while it loads, the failure icon when it did not load,
 * and what [loaded] draws of it once it is there.
 */
@Composable
internal fun ImageBox(
  state: ThumbnailState,
  modifier: Modifier,
  loaded: @Composable BoxScope.(ThumbnailState.Loaded) -> Unit,
) {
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
      is ThumbnailState.Loaded -> loaded(state)
    }
  }
}

/** The loaded image of [state] drawn by [painter] over the box, fading in when it is fresh. */
@Composable
internal fun BoxScope.FadingImage(
  state: ThumbnailState.Loaded,
  painter: Painter,
  contentScale: ContentScale,
) {
  val fade = remember(state) { if (state.fresh) Animatable(0f) else null }
  if (fade != null) {
    LaunchedEffect(state) { fade.animateTo(1f, tween(FADE_MILLIS)) }
  }
  Image(
    painter = painter,
    contentDescription = null,
    modifier =
      Modifier.matchParentSize()
        .then(if (fade == null) Modifier else Modifier.graphicsLayer { alpha = fade.value })
        .testTag(THUMBNAIL_IMAGE_TAG),
    contentScale = contentScale,
  )
}
