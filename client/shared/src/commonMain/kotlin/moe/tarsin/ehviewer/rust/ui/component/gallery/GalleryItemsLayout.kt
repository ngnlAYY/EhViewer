package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridItemScope
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.Footer
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.processToken
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.ListLayout
import uniffi.ehviewer.ThumbnailKey

/**
 * The galleries of a list in detail mode or in thumbnail mode, as [layout] says, keyed by [key]
 * with the footer after them. [detail] draws the gallery at an index at the height of its row,
 * [thumbnail] its card in thumbnail mode, where the maps of the loaded pictures' shapes are given.
 * The first and the last gallery that show go to [onShown], and the thumbnails [prefetch] names for
 * the last one are warmed; a new [owner] or another [revision] of the rows reports them again. A
 * change of [scrollResets] scrolls back to the start.
 */
@Composable
fun GalleryItemsLayout(
  layout: ListLayout,
  count: Int,
  revision: ULong,
  key: (Int) -> Any,
  contentType: String,
  footer: ListFooter,
  onRetry: () -> Unit,
  owner: Any,
  onShown: (Int) -> Unit,
  prefetch: (Int) -> List<ThumbnailKey>,
  scrollResets: Any,
  listTag: String,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
  detail: @Composable LazyGridItemScope.(index: Int, height: Dp) -> Unit,
  thumbnail:
    @Composable
    LazyStaggeredGridItemScope.(index: Int, shapes: MutableMap<ThumbnailKey, Float>) -> Unit,
) {
  val currentCount = rememberUpdatedState(count)
  val currentRevision = rememberUpdatedState(revision)
  val itemHeight = listItemHeight(layout.thumbSize)
  val shapes = remember { HashMap<ThumbnailKey, Float>() }
  if (!layout.grid) {
    ResetEffect(scrollResets) { grid.scrollToItem(0) }
    ShownEffect(grid, owner, currentCount, currentRevision, onShown, prefetch) {
      grid.layoutInfo.visibleItemsInfo.map { it.index }
    }
    FastScrollLazyVerticalGrid(
      columns = GridCells.Adaptive(if (layout.wideColumns) WideColumn else NarrowColumn),
      listModifier = Modifier.testTag(listTag),
      modifier = Modifier.fillMaxSize(),
      state = grid,
      contentPadding = padding,
      verticalArrangement = Arrangement.spacedBy(DetailInterval),
      horizontalArrangement = Arrangement.spacedBy(DetailInterval),
    ) {
      items(count, key = key, contentType = { contentType }) { detail(it, itemHeight) }
      if (footer != ListFooter.Nothing) {
        item(key = "footer", contentType = "footer", span = { GridItemSpan(maxLineSpan) }) {
          Footer(footer, onRetry)
        }
      }
    }
  } else {
    ResetEffect(scrollResets) { staggered.scrollToItem(0) }
    ShownEffect(staggered, owner, currentCount, currentRevision, onShown, prefetch) {
      staggered.layoutInfo.visibleItemsInfo.map { it.index }
    }
    FastScrollLazyVerticalStaggeredGrid(
      columns = StaggeredGridCells.Fixed(layout.thumbColumns.toInt()),
      listModifier = Modifier.testTag(listTag),
      modifier = Modifier.fillMaxSize(),
      state = staggered,
      contentPadding = padding,
      verticalItemSpacing = GridInterval,
      horizontalArrangement = Arrangement.spacedBy(GridInterval),
    ) {
      items(count, key = key, contentType = { contentType }) { thumbnail(it, shapes) }
      if (footer != ListFooter.Nothing) {
        item(key = "footer", contentType = "footer", span = StaggeredGridItemSpan.FullLine) {
          Footer(footer, onRetry)
        }
      }
    }
  }
}

/**
 * Runs [reset] for each new value of [resets]. The value last seen is saved, so a list that comes
 * back with its saved scroll position keeps it while the value is the same. The values count from
 * the start of the process, so the first one after an earlier process saved the position is only
 * noted.
 */
@Composable
private fun ResetEffect(resets: Any, reset: suspend () -> Unit) {
  var seen by rememberSaveable { mutableStateOf<String?>(null) }
  LaunchedEffect(resets) {
    val current = "$processToken/$resets"
    if (seen != current) {
      if (seen?.startsWith("$processToken/") != false) reset()
      seen = current
    }
  }
}

/**
 * Reports the first and the last of the [visible] indices that are galleries, each time one of them
 * or the [revision] of the rows changes. The first tells that the page before the loaded ones is
 * near, the last the page after them; rows loaded anew have other pages around the same indices.
 */
@Composable
private fun ShownEffect(
  state: Any,
  owner: Any,
  count: State<Int>,
  revision: State<ULong>,
  onShown: (Int) -> Unit,
  prefetch: (Int) -> List<ThumbnailKey>,
  visible: () -> List<Int>,
) {
  val loader = LocalThumbnailLoader.current
  LaunchedEffect(state, owner, loader) {
    snapshotFlow {
      val shown = visible().filter { it < count.value }
      Triple(revision.value, shown.firstOrNull(), shown.lastOrNull())
    }
      .distinctUntilChanged()
      .collect { (_, first, last) ->
        if (first != null && last != null) {
          onShown(first)
          if (last != first) onShown(last)
          loader.prefetch(prefetch(last))
        }
      }
  }
}
