package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.EhSearchBar
import moe.tarsin.ehviewer.rust.ui.component.EmptyState
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.LoadFailure
import moe.tarsin.ehviewer.rust.ui.component.LoadingIndicator
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import uniffi.ehviewer.GalleryItem
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListFooter

/** The test tag of the list's scrolling layout. */
const val LIST_TAG = "gallery-list"

/** The test tag of the gallery at [index]. */
fun galleryTag(index: Int): String = "gallery-$index"

/** The test tag of the search bar's menu button. */
const val MENU_BUTTON_TAG = "list-menu"

/** The test tag of the button that opens the toplist sheet. */
const val TOPLIST_BUTTON_TAG = "toplist-button"

/** The test tag of the list's spinner. */
const val LIST_SPINNER_TAG = "list-spinner"

/** The test tag of the list's failure tip. */
const val LIST_FAILURE_TAG = "list-failure"

/** The test tag of the footer's retry button area. */
const val LIST_FOOTER_TAG = "list-footer"

/** The space the search bar's frame takes above the first gallery, below the status bar. */
private val SearchBarSpace = 72.dp

/** How blurred the screen is behind the open toplist sheet. */
private val SheetBlur = 10.dp

private val MarginHorizontal = 12.dp
private val MarginVertical = 4.dp
private val DetailInterval = 12.dp
private val GridInterval = 4.dp
private val WideColumn = 480.dp
private val NarrowColumn = 320.dp
private val FailureWidth = 228.dp
private val MinimumItemHeight = 120.dp
private const val ITEM_HEIGHT_FACTOR = 9
private const val RATIO_MIN = 0.5f
private const val RATIO_MAX = 1.5f
private const val LIGHT_SCRIM = 0.9f
private const val DARK_SCRIM = 0.5f
private const val PREFETCH_DETAIL = 5

private fun ListFab.icon() =
  when (this) {
    ListFab.SHUFFLE -> EhIcons.Shuffle
    ListFab.REFRESH -> Icons.Default.Refresh
    ListFab.GO_TO -> EhIcons.GoTo
    ListFab.LAST_PAGE -> EhIcons.LastPage
  }

private fun GalleryItem.card(grid: Boolean) =
  GalleryCardData(
    title = title,
    uploader = uploader,
    uploaderDisowned = disowned,
    rating = rating,
    favorite = favorite,
    favoriteText = favoriteText,
    downloaded = downloaded,
    language = language,
    pages = if (grid) badgePages else pages,
    badge = badge,
    posted = posted,
  )

/**
 * The gallery list of an entry: the search bar's frame over the galleries in detail or thumbnail
 * mode, with the pull to refresh, the action buttons, the toplist sheet and the dialogs. The state
 * is the [surface]'s snapshot; [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GalleryListScreen(
  surface: GalleryListSurface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val snapshot by surface.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  val padding =
    PaddingValues(
      start = MarginHorizontal + navigation.calculateStartPadding(direction),
      top = statusTop + SearchBarSpace + MarginVertical,
      end = MarginHorizontal + navigation.calculateEndPadding(direction),
      bottom = navigation.calculateBottomPadding() + MarginVertical,
    )
  var sheetOpen by remember { mutableStateOf(false) }
  val hidden by rememberUpdatedState(state.fabsHidden)
  val hide =
    remember(surface) {
      object : NestedScrollConnection {
        override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
          if (available.y < 0f && !hidden) surface.setFabsHidden(true)
          if (available.y > 0f && hidden) surface.setFabsHidden(false)
          return Offset.Zero
        }
      }
    }
  val blur by animateDpAsState(if (sheetOpen) SheetBlur else 0.dp)
  Box(modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().then(if (blur > 0.dp) Modifier.blur(blur) else Modifier)) {
      ListContent(state, surface, padding)
      Box(
        Modifier.align(Alignment.TopCenter)
          .fillMaxWidth()
          .height(statusTop)
          .background(
            MaterialTheme.colorScheme.background.copy(
              alpha =
                if (MaterialTheme.colorScheme.background.luminance() < 0.5f) DARK_SCRIM
                else LIGHT_SCRIM
            )
          )
      )
      EhSearchBar(
        state = rememberTextFieldState(),
        title = state.title,
        hint = state.searchHint,
        expanded = false,
        onExpandedChange = {},
        onSearch = {},
        onMenu = onMenu,
        modifier = Modifier.align(Alignment.TopCenter),
        menuModifier = Modifier.testTag(MENU_BUTTON_TAG),
        trailing = {
          if (state.toplists != null) {
            IconButton(
              onClick = { sheetOpen = true },
              modifier = Modifier.testTag(TOPLIST_BUTTON_TAG),
            ) {
              Icon(EhIcons.Bookmarks, contentDescription = null)
            }
          }
        },
      )
      if (state.fabs.isNotEmpty()) {
        FabLayout(
          icons = state.fabs.map { it.icon() },
          expanded = state.fabsExpanded,
          hidden = state.fabsHidden,
          onExpandedChange = surface::setFabsExpanded,
          onClick = { surface.fab(state.fabs[it]) },
          modifier = Modifier.align(Alignment.BottomEnd).padding(navigation),
        )
      }
    }
    state.toplists?.let { sheet ->
      ToplistSideSheet(
        sheet = sheet,
        visible = sheetOpen,
        onDismiss = { sheetOpen = false },
        onPick = {
          sheetOpen = false
          surface.pickToplist(it)
        },
      )
    }
    val snackbars = remember { SnackbarHostState() }
    SnackbarHost(snackbars, Modifier.align(Alignment.BottomCenter).padding(navigation))
    val notice = state.actions.notice
    LaunchedEffect(notice) {
      if (notice != null) {
        snackbars.showSnackbar(notice)
        surface.dismissNotice()
      }
    }
  }
  state.dialog?.let { ListDialogs(it, surface, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, surface, labels) }
}

/** The body of the list under the search bar's frame. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ListContent(
  state: GalleryListSnapshot,
  surface: GalleryListSurface,
  padding: PaddingValues,
) {
  val refreshState = rememberPullToRefreshState()
  PullToRefreshBox(
    isRefreshing = state.refreshing,
    onRefresh = surface::pull,
    modifier = Modifier.fillMaxSize(),
    state = refreshState,
    enabled = state.pullOffered,
    indicator = {
      PullToRefreshDefaults.LoadingIndicator(
        state = refreshState,
        isRefreshing = state.refreshing,
        modifier = Modifier.align(Alignment.TopCenter).padding(top = padding.calculateTopPadding()),
      )
    },
  ) {
    Rows(state, surface, padding)
    when (val body = state.body) {
      ListBody.Spinner ->
        Surface(Modifier.fillMaxSize()) {
          Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(Modifier.testTag(LIST_SPINNER_TAG))
          }
        }
      is ListBody.Failed ->
        Surface(Modifier.fillMaxSize()) {
          ErrorTip(
            body.message,
            Modifier.widthIn(max = FailureWidth)
              .clip(MaterialTheme.shapes.small)
              .clickable(onClick = surface::retry)
              .testTag(LIST_FAILURE_TAG),
          )
        }
      is ListBody.Empty -> EmptyState(body.message, Modifier.widthIn(max = FailureWidth))
      ListBody.Rows -> Unit
    }
  }
}

/** The galleries in detail mode or in thumbnail mode. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Rows(state: GalleryListSnapshot, surface: GalleryListSurface, padding: PaddingValues) {
  val layout = state.layout
  val density = LocalDensity.current
  val loader = LocalThumbnailLoader.current
  val items = state.items
  val itemHeight: Dp =
    with(density) {
      (layout.thumbSize.toInt().toDp() * ITEM_HEIGHT_FACTOR).coerceAtLeast(MinimumItemHeight)
    }
  val footer = state.footer
  if (!layout.grid) {
    val grid = rememberLazyGridState()
    LaunchedEffect(state.scrollResets) { grid.scrollToItem(0) }
    LaunchedEffect(grid, surface, loader) {
      snapshotFlow { grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1 }
        .distinctUntilChanged()
        .collect { index ->
          if (index in items.indices) {
            surface.itemShown(index)
            loader.prefetch(surface.prefetch(index))
          }
        }
    }
    FastScrollLazyVerticalGrid(
      columns = GridCells.Adaptive(if (layout.wideColumns) WideColumn else NarrowColumn),
      listModifier = Modifier.testTag(LIST_TAG),
      modifier = Modifier.fillMaxSize(),
      state = grid,
      contentPadding = padding,
      verticalArrangement = Arrangement.spacedBy(DetailInterval),
      horizontalArrangement = Arrangement.spacedBy(DetailInterval),
    ) {
      items(items.size) { index ->
        val item = items[index]
        GalleryListItem(
          data = item.card(grid = false),
          onClick = { surface.openItem(index) },
          onLongClick = { surface.longPress(index) },
          modifier = Modifier.height(itemHeight).testTag(galleryTag(index)),
        ) { thumbnail ->
          ThumbnailImage(item.thumbnail, thumbnail.fillMaxHeight())
        }
      }
      if (footer != ListFooter.Nothing) {
        item(span = { GridItemSpan(maxLineSpan) }) { Footer(footer, surface) }
      }
    }
  } else {
    val grid = rememberLazyStaggeredGridState()
    LaunchedEffect(state.scrollResets) { grid.scrollToItem(0) }
    LaunchedEffect(grid, surface, loader) {
      snapshotFlow { grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1 }
        .distinctUntilChanged()
        .collect { index ->
          if (index in items.indices) {
            surface.itemShown(index)
            loader.prefetch(surface.prefetch(index))
          }
        }
    }
    FastScrollLazyVerticalStaggeredGrid(
      columns = StaggeredGridCells.Fixed(layout.thumbColumns.toInt()),
      listModifier = Modifier.testTag(LIST_TAG),
      modifier = Modifier.fillMaxSize(),
      state = grid,
      contentPadding = padding,
      verticalItemSpacing = GridInterval,
      horizontalArrangement = Arrangement.spacedBy(GridInterval),
    ) {
      items(items.size) { index ->
        val item = items[index]
        GalleryGridItem(
          data = item.card(grid = true),
          onClick = { surface.openItem(index) },
          onLongClick = { surface.longPress(index) },
          modifier = Modifier.testTag(galleryTag(index)),
        ) {
          ThumbnailImage(
            item.thumbnail,
            Modifier.fillMaxWidth().aspectRatio(item.thumbnailRatio.coerceIn(RATIO_MIN, RATIO_MAX)),
          )
        }
      }
      if (footer != ListFooter.Nothing) {
        item(span = StaggeredGridItemSpan.FullLine) { Footer(footer, surface) }
      }
    }
  }
}

/** What follows the last gallery: the progress or the failure of the next page. */
@Composable
private fun Footer(footer: ListFooter, surface: GalleryListSurface) {
  Box(Modifier.fillMaxWidth().testTag(LIST_FOOTER_TAG), contentAlignment = Alignment.Center) {
    when (footer) {
      ListFooter.Nothing -> Unit
      ListFooter.Loading -> LoadingIndicator()
      is ListFooter.Failed -> LoadFailure(footer.message, footer.retryText, surface::retry)
    }
  }
}
