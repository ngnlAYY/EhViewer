package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.image.PreviewImage
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailState
import moe.tarsin.ehviewer.rust.ui.image.rememberPreview
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.GalleryDetailScreenInterface
import uniffi.ehviewer.PreviewCell
import uniffi.ehviewer.PreviewState

/** The test tag of the preview at [position]. */
fun previewTag(position: Int): String = "preview-$position"

/** The test tag of the failure of the previews. */
const val PREVIEWS_FAILED_TAG = "previews-failed"

/** The cells of the previews, then what says that more of them load or did not. */
internal fun LazyGridScope.previews(page: DetailPage, screen: GalleryDetailScreenInterface) {
  items(page.previews.size, key = { page.previews[it].position }, contentType = { "preview" }) {
    index ->
    PreviewItem(page.previews[index], screen)
  }
  when (val state = page.previewsState) {
    PreviewState.Idle -> Unit
    PreviewState.Loading ->
      full("previews-loading") {
        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
          CircularWavyProgressIndicator()
        }
      }
    is PreviewState.Failed ->
      full("previews-failed") {
        Box(
          Modifier.fillMaxWidth().padding(16.dp).testTag(PREVIEWS_FAILED_TAG),
          contentAlignment = Alignment.Center,
        ) {
          Text(
            state.message,
            Modifier.clickable(onClick = screen::retryPreviews),
            style = MaterialTheme.typography.bodyLarge,
          )
        }
      }
  }
}

/** A preview over its page number; a long press loads a failed one again. */
@Composable
private fun PreviewItem(cell: PreviewCell, screen: GalleryDetailScreenInterface) {
  Column(horizontalAlignment = Alignment.CenterHorizontally) {
    val key = cell.image
    var attempt by remember(key?.url) { mutableIntStateOf(0) }
    val loaded = key?.let { rememberPreview(it, attempt) }
    Box(
      Modifier.fillMaxWidth()
        .aspectRatio(DEFAULT_THUMB_RATIO)
        .clip(RoundedCornerShape(12.dp))
        .background(MaterialTheme.colorScheme.surfaceVariant)
        .combinedClickable(
          onClick = { screen.openPreview(cell.position) },
          onLongClick = { if (loaded == ThumbnailState.Failed) attempt++ },
        )
        .testTag(previewTag(cell.position))
    ) {
      if (key != null && loaded != null) PreviewImage(key, loaded, Modifier.fillMaxSize())
    }
    Text(
      (cell.position + 1).toString(),
      Modifier.padding(top = 4.dp),
      style = MaterialTheme.typography.labelMedium,
    )
  }
}
