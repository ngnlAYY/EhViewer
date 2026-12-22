package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.GalleryDetailScreenInterface

/** The test tag of the error of the page. */
const val DETAIL_ERROR_TAG = "detail-error"

/** The test tag of the spinner of the page. */
const val DETAIL_LOADING_TAG = "detail-loading"

/** The space above a section of the page. */
private val Section = 16.dp

/** The page of a gallery: header, actions, rating, tags, comments and previews. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun GalleryDetailContent(
  content: DetailContent,
  screen: GalleryDetailScreenInterface,
  expanded: Boolean,
  padding: PaddingValues,
  modifier: Modifier = Modifier,
) {
  val grid = rememberLazyGridState()
  val loader = LocalThumbnailLoader.current
  val currentPreviews by
    rememberUpdatedState((content.state as? DetailState.Loaded)?.page?.previews.orEmpty())
  LaunchedEffect(grid, screen, loader) {
    // What was visible last: a preview is reported each time it comes into view, also after the
    // grid emptied and filled again. Rust reads each page once.
    var reported = emptySet<Int>()
    snapshotFlow {
      grid.layoutInfo.visibleItemsInfo
        .asSequence()
        .filter { it.contentType == "preview" }
        .mapNotNull { it.key as? Int }
        .toList()
    }
      .distinctUntilChanged()
      .collect { visiblePositions ->
        val previews = currentPreviews
        val before = reported
        reported = if (previews.isEmpty()) emptySet() else visiblePositions.toSet()
        if (visiblePositions.isEmpty() || previews.isEmpty()) return@collect
        // Before the new cells ask for their pages: pages waiting far from all that show are
        // dropped.
        screen.previewsInView(visiblePositions.first(), visiblePositions.last())
        for (pos in visiblePositions) {
          if (pos !in before) screen.previewShown(pos)
        }
        val lastPos = visiblePositions.last()
        val lastIndex = previews.indexOfFirst { it.position == lastPos }
        if (lastIndex >= 0) loader.prefetchPreviews(screen.prefetch(lastIndex.toUInt()))
      }
  }
  FastScrollLazyVerticalGrid(
    columns = GridCells.Fixed(content.previewColumns.toInt()),
    modifier = modifier.fillMaxSize(),
    state = grid,
    contentPadding = padding,
    verticalArrangement = Arrangement.spacedBy(8.dp),
    horizontalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    full("header") { DetailHeader(content, screen, expanded, Modifier.padding(top = Section)) }
    if (!expanded)
      full("buttons") { DetailButtons(content, screen, Modifier.padding(top = Section + 4.dp)) }
    when (val state = content.state) {
      DetailState.Loading ->
        full("loading") {
          Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
            CircularWavyProgressIndicator(Modifier.testTag(DETAIL_LOADING_TAG))
          }
        }
      is DetailState.Failed ->
        full("error") {
          Box(
            Modifier.fillMaxWidth()
              .height(280.dp)
              .clickable(onClick = screen::retry)
              .testTag(DETAIL_ERROR_TAG)
          ) {
            ErrorTip(state.message)
          }
        }
      is DetailState.Loaded -> loaded(state.page, screen, expanded)
    }
  }
}

/** An item over the whole width of the grid, its own content type. */
internal fun LazyGridScope.full(key: String, content: @Composable () -> Unit) =
  item(key = key, contentType = key, span = { GridItemSpan(maxLineSpan) }) { content() }

private fun LazyGridScope.loaded(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  expanded: Boolean,
) {
  if (page.newerVersions.isNotEmpty())
    full("newer") { NewerVersions(page, screen, Modifier.padding(top = Section)) }
  full("actions") {
    ActionRow(page, screen, Modifier.padding(top = if (expanded) Section else 12.dp))
  }
  full("rating") { DetailRatingRow(page, screen, Modifier.padding(top = 8.dp)) }
  full("tags") { DetailTags(page, screen, Modifier.padding(top = 12.dp)) }
  page.comments?.let { comments ->
    full("comments") {
      DetailComments(comments, screen, Modifier.padding(top = Section, bottom = Section))
    }
  }
  previews(page, screen)
}
