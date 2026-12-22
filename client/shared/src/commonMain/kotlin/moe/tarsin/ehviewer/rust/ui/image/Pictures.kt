package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.ImageBitmap

/** The picture at [address] once it loaded; null while it loads and when it did not load. */
@Composable
fun rememberPicture(address: String): ImageBitmap? {
  val loader = LocalThumbnailLoader.current
  val state =
    rememberImageLoad(
      loader,
      address,
      { loader.cachedPicture(address) },
      { loader.loadPicture(address) },
    )
  return (state as? ThumbnailState.Loaded)?.image
}
