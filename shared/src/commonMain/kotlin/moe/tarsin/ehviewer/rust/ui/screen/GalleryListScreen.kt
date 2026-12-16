package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.ExperimentalFoundationApi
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.LocalTip
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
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
import moe.tarsin.ehviewer.rust.ui.component.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.SearchSuggestion
import moe.tarsin.ehviewer.rust.ui.component.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.GalleryItem
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.SuggestionSource

/** The test tag of the list's scrolling layout. */
const val LIST_TAG = "gallery-list"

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

/** The test tag of the list's failure tip. */
const val LIST_FAILURE_TAG = "list-failure"

/** The test tag of the footer's retry button area. */
const val LIST_FOOTER_TAG = "list-footer"

/** How blurred the screen is behind the open toplist sheet. */
internal val SheetBlur = 10.dp

private val CompactMargin = 12.dp
private val MediumMargin = 20.dp
private val WideMargin = 76.dp
private const val MEDIUM_WIDTH = 600
private const val WIDE_WIDTH = 720
internal val MarginVertical = 4.dp
internal val DetailInterval = 12.dp
internal val GridInterval = 4.dp
internal val WideColumn = 480.dp
internal val NarrowColumn = 320.dp
internal val FailureWidth = 228.dp
internal val MinimumItemHeight = 120.dp
internal const val ITEM_HEIGHT_FACTOR = 9
internal const val RATIO_MIN = 0.5f
internal const val RATIO_MAX = 1.5f
private const val PREFETCH_DETAIL = 5

private fun ListFab.icon() =
  when (this) {
    ListFab.SHUFFLE -> EhIcons.Shuffle
    ListFab.REFRESH -> Icons.Default.Refresh
    ListFab.GO_TO -> EhIcons.GoTo
    ListFab.LAST_PAGE -> EhIcons.LastPage
  }

internal fun GalleryItem.card(grid: Boolean) =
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
    Box(Modifier.fillMaxSize().then(if (blur > 0.dp) Modifier.blur(blur) else Modifier)) {
      SearchBarScreen(
        state = field,
        title = state.title,
        hint = state.searchHint,
        expanded = searching?.bar?.expanded == true,
        onExpandedChange = search::setExpanded,
        onSearch = search::submit,
        onMenu = onMenu,
        suggestions =
          searching?.bar?.suggestions.orEmpty().map {
            SearchSuggestion(
              keyword = it.keyword,
              hint = it.hint,
              opensGallery = it.source == SuggestionSource.OPEN_GALLERY,
              deletable = it.source == SuggestionSource.HISTORY,
            )
          },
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
          hidden = state.fabsHidden || searching?.bar?.expanded == true,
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
    val tip = LocalTip.current
    val notice = state.actions.notice
    LaunchedEffect(notice) {
      if (notice != null) {
        tip(notice)
        surface.dismissNotice()
      }
    }
    val searchNotice = searching?.notice
    LaunchedEffect(searchNotice) {
      if (searchNotice != null) {
        tip(searchNotice)
        search.dismissNotice()
      }
    }
  }
  state.dialog?.let { ListDialogs(it, surface, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, surface, labels) }
  searching?.dialog?.let { SearchDialogs(it, search, labels) }
  searching?.let { AccountDialogs(it.account, search.accountActions(), labels, LocalTip.current) }
}

/**
 * Keeps the search field and Rust's search text in step: the text the user types goes to [onTyped];
 * a text Rust sets, such as a picked tag, replaces the field's.
 */
@Composable
internal fun FollowSearchText(field: TextFieldState, text: String, onTyped: (String) -> Unit) {
  val typed by rememberUpdatedState(onTyped)
  val sent = remember { ArrayDeque<String>() }
  LaunchedEffect(text) {
    if (text in sent) {
      while (sent.removeFirst() != text) {}
    } else {
      sent.clear()
      field.setTextAndPlaceCursorAtEnd(text)
    }
  }
  LaunchedEffect(field) {
    snapshotFlow { field.text.toString() }
      .collect {
        if (sent.lastOrNull() != it && (sent.isNotEmpty() || it != text)) {
          sent.addLast(it)
          typed(it)
        }
      }
  }
}

/**
 * The space at the sides of the galleries: it grows with the smallest width of the window, and
 * grows more on a wide window in landscape.
 */
@Composable
internal fun listMarginHorizontal(): Dp {
  val size = LocalWindowInfo.current.containerSize
  val density = LocalDensity.current
  val (width, height) = with(density) { size.width.toDp().value to size.height.toDp().value }
  return when {
    minOf(width, height) >= WIDE_WIDTH && width > height -> WideMargin
    minOf(width, height) >= MEDIUM_WIDTH -> MediumMargin
    else -> CompactMargin
  }
}

/** The height of a gallery of the list with details, for the thumbnail size setting [thumbSize]. */
@Composable
internal fun listItemHeight(thumbSize: UInt): Dp =
  with(LocalDensity.current) {
    (thumbSize.toInt().toDp() * ITEM_HEIGHT_FACTOR).coerceAtLeast(MinimumItemHeight)
  }

/** The body of the list under the search bar's frame. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ListContent(
  state: GalleryListSnapshot,
  surface: GalleryListSurface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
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
    Rows(state, surface, padding, grid, staggered)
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
  val itemHeight = listItemHeight(layout.thumbSize)
  val footer = state.footer
  if (!layout.grid) {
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
        item(span = { GridItemSpan(maxLineSpan) }) { Footer(footer, surface::retry) }
      }
    }
  } else {
    LaunchedEffect(state.scrollResets) { staggered.scrollToItem(0) }
    LaunchedEffect(staggered, surface, loader) {
      snapshotFlow { staggered.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1 }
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
      state = staggered,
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
        item(span = StaggeredGridItemSpan.FullLine) { Footer(footer, surface::retry) }
      }
    }
  }
}

/** What follows the last gallery: the progress or the failure of the next page. */
@Composable
internal fun Footer(footer: ListFooter, onRetry: () -> Unit) {
  Box(Modifier.fillMaxWidth().testTag(LIST_FOOTER_TAG), contentAlignment = Alignment.Center) {
    when (footer) {
      ListFooter.Nothing -> Unit
      ListFooter.Loading -> LoadingIndicator()
      is ListFooter.Failed -> LoadFailure(footer.message, footer.retryText, onRetry)
    }
  }
}
