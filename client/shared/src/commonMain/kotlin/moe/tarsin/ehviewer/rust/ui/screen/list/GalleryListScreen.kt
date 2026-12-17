package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.ExperimentalFoundationApi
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.LocalTip
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.Footer
import moe.tarsin.ehviewer.rust.ui.component.RefreshableListBody
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.ActionSheetDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.FailureWidth
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GridInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.MarginVertical
import moe.tarsin.ehviewer.rust.ui.component.gallery.NarrowColumn
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MAX
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MIN
import moe.tarsin.ehviewer.rust.ui.component.gallery.WideColumn
import moe.tarsin.ehviewer.rust.ui.component.gallery.card
import moe.tarsin.ehviewer.rust.ui.component.gallery.listItemHeight
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListFooter

/** The test tag of the gallery at [index]. */
fun galleryTag(index: Int): String = "gallery-$index"

/** The test tag of the search bar's menu button. */
const val MENU_BUTTON_TAG = "list-menu"

/** The test tag of the button that opens the toplist sheet. */
const val TOPLIST_BUTTON_TAG = "toplist-button"

/** The test tag of the button that opens the quick search sheet. */
const val QUICK_BUTTON_TAG = "quick-button"

/** The test tag of the list's spinner. */
const val LIST_SPINNER_TAG = "list-spinner"

private fun ListFab.icon() =
  when (this) {
    ListFab.SHUFFLE -> EhIcons.Shuffle
    ListFab.REFRESH -> Icons.Default.Refresh
    ListFab.GO_TO -> EhIcons.GoTo
    ListFab.LAST_PAGE -> EhIcons.LastPage
  }

/**
 * The gallery list of an entry: the search bar over the galleries in detail or thumbnail mode, with
 * the pull to refresh, the action buttons, the toplist sheet or the quick search sheet and the
 * dialogs. The state is the [surface]'s and the [search]'s snapshot; [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GalleryListScreen(
  surface: GalleryListSurface,
  search: ListSearchSurface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val snapshot by surface.snapshot.collectAsState(null)
  val searchSnapshot by search.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val searching = searchSnapshot
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fabsHidden, surface::setFabsHidden)
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, searching?.bar?.text.orEmpty(), search::textChanged)
  val offset = rememberSearchBarOffset()
  LaunchedEffect(state.body, state.refreshing) {
    if (state.body == ListBody.Spinner || state.refreshing) offset.reset()
  }
  val grid = rememberLazyGridState()
  val staggered = rememberLazyStaggeredGridState()
  Box(modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().animatedBlur(sheetOpen)) {
      SearchBarScreen(
        state = field,
        title = state.title,
        hint = state.searchHint,
        expanded = searching?.bar?.expanded == true,
        onExpandedChange = search::setExpanded,
        onSearch = search::submit,
        onMenu = onMenu,
        suggestions = searching?.bar?.suggestions.orEmpty().shown(),
        onSuggestion = search::tapSuggestion,
        onDeleteSuggestion = search::deleteSuggestion,
        onImageSearch = search::openImageSearch,
        modifier = Modifier.fillMaxSize(),
        offset = offset,
        menuModifier = Modifier.testTag(MENU_BUTTON_TAG),
        trailing = {
          IconButton(
            onClick = { sheetOpen = true },
            modifier =
              Modifier.testTag(
                if (state.toplists != null) TOPLIST_BUTTON_TAG else QUICK_BUTTON_TAG
              ),
          ) {
            Icon(EhIcons.Bookmarks, contentDescription = searching?.bar?.quickSearchText)
          }
          searching?.let { AccountButton(it.account, onClick = search::accountTapped) }
        },
        filter = searching?.let { { SearchFilter(it.filter, search) } },
      ) { barPadding ->
        ListContent(
          state,
          surface,
          PaddingValues(
            start = margin + navigation.calculateStartPadding(direction),
            top = barPadding.calculateTopPadding() + MarginVertical,
            end = margin + navigation.calculateEndPadding(direction),
            bottom = navigation.calculateBottomPadding() + MarginVertical,
          ),
          grid,
          staggered,
        )
      }
      if (state.fabs.isNotEmpty()) {
        FabLayout(
          icons = state.fabs.map { it.icon() },
          expanded = state.fabsExpanded,
          hidden = delayedFabHidden(state.fabsHidden || searching?.bar?.expanded == true),
          onExpandedChange = surface::setFabsExpanded,
          onClick = { surface.fab(state.fabs[it]) },
          modifier = Modifier.align(Alignment.BottomEnd).padding(navigation).snackbarPadding(),
        )
      }
    }
    val toplists = state.toplists
    if (toplists != null) {
      ToplistSideSheet(
        sheet = toplists,
        visible = sheetOpen,
        onDismiss = { sheetOpen = false },
        onPick = {
          sheetOpen = false
          surface.pickToplist(it)
        },
      )
    } else if (searching != null) {
      QuickSearchSheet(
        sheet = searching.quick,
        visible = sheetOpen,
        onDismiss = { sheetOpen = false },
        surface = search,
        firstVisible = {
          if (state.layout.grid) staggered.firstVisibleItemIndex else grid.firstVisibleItemIndex
        },
      )
    }
    NoticeEffect(state.actions.notice, surface::dismissNotice)
    NoticeEffect(searching?.notice, search::dismissNotice)
  }
  state.dialog?.let { ListDialogs(it, surface, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, surface, labels) }
  searching?.dialog?.let { SearchDialogs(it, search, labels) }
  searching?.let { AccountDialogs(it.account, search.accountActions(), labels, LocalTip.current) }
}

/** The body of the list under the search bar's frame. */
@Composable
private fun ListContent(
  state: GalleryListSnapshot,
  surface: GalleryListSurface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  RefreshableListBody(
    body = state.body,
    refreshing = state.refreshing,
    pullOffered = state.pullOffered,
    onRefresh = surface::pull,
    onRetry = surface::retry,
    padding = padding,
    failureWidth = FailureWidth,
    spinnerTag = LIST_SPINNER_TAG,
    failureTag = LIST_FAILURE_TAG,
  ) {
    Rows(state, surface, padding, grid, staggered)
  }
}

/** The galleries in detail mode or in thumbnail mode. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Rows(
  state: GalleryListSnapshot,
  surface: GalleryListSurface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  val layout = state.layout
  val loader = LocalThumbnailLoader.current
  val items = state.items
  val currentCount by rememberUpdatedState(items.size)
  val itemHeight = listItemHeight(layout.thumbSize)
  val footer = state.footer
  if (!layout.grid) {
    LaunchedEffect(state.scrollResets) { grid.scrollToItem(0) }
    LaunchedEffect(grid, surface, loader) {
      snapshotFlow {
        val index = grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1
        if (index in 0 until currentCount) index else -1
      }
        .distinctUntilChanged()
        .collect { index ->
          if (index >= 0) {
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
      items(items.size, key = { items[it].gid }, contentType = { "gallery" }) { index ->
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
        item(key = "footer", contentType = "footer", span = { GridItemSpan(maxLineSpan) }) {
          Footer(footer, surface::retry)
        }
      }
    }
  } else {
    LaunchedEffect(state.scrollResets) { staggered.scrollToItem(0) }
    LaunchedEffect(staggered, surface, loader) {
      snapshotFlow {
        val index = staggered.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1
        if (index in 0 until currentCount) index else -1
      }
        .distinctUntilChanged()
        .collect { index ->
          if (index >= 0) {
            surface.itemShown(index)
            loader.prefetch(surface.prefetch(index))
          }
        }
    }
    FastScrollLazyVerticalStaggeredGrid(
      columns = StaggeredGridCells.Fixed(layout.thumbColumns.toInt()),
      listModifier = Modifier.testTag(LIST_TAG),
      modifier = Modifier.fillMaxSize(),
      state = staggered,
      contentPadding = padding,
      verticalItemSpacing = GridInterval,
      horizontalArrangement = Arrangement.spacedBy(GridInterval),
    ) {
      items(items.size, key = { items[it].gid }, contentType = { "gallery" }) { index ->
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
        item(key = "footer", contentType = "footer", span = StaggeredGridItemSpan.FullLine) {
          Footer(footer, surface::retry)
        }
      }
    }
  }
}
