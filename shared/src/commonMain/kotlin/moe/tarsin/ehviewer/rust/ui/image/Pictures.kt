package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.ImageBitmap

/** The picture at [address] once it loaded; null while it loads and when it did not load. */
@Composable
fun rememberPicture(address: String): State<ImageBitmap?> {
  val loader = LocalThumbnailLoader.current
  val cached = remember(address, loader) { loader.cachedPicture(address) }
  return produceState(cached, address, loader) {
    if (cached == null) {
      value =
        try {
          loader.loadPicture(address)
        } catch (_: ImageLoadException) {
          null
        }
    }
  }
}
