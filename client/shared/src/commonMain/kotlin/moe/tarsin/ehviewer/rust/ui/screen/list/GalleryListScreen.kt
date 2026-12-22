package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.RefreshableListBody
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.ActionSheetDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.FailureWidth
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridThumbnail
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryItemsLayout
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.MarginVertical
import moe.tarsin.ehviewer.rust.ui.component.gallery.card
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.EntryAccountInterface
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.GalleryListInterface
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.ListSearchSnapshot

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
 * dialogs. The state is the snapshots of [list] and [search]; the search bar's inputs go to [bar],
 * the account button's to [account] and the action sheet's to [actions]. [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GalleryListScreen(
  list: EntryView<GalleryListInterface, GalleryListSnapshot>,
  search: EntryView<ListSearchInterface, ListSearchSnapshot>,
  bar: EntrySearchInterface,
  account: EntryAccountInterface,
  actions: EntryActionsInterface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val searching = search.shown()
  val state = list.shown() ?: return
  val handle = list.handle
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fabsHidden, handle::setFabsHidden)
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, searching?.bar?.text.orEmpty(), bar::setText)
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
        onExpandedChange = bar::setExpanded,
        onSearch = bar::submit,
        onMenu = onMenu,
        suggestions = searching?.bar?.suggestions.orEmpty().toSuggestions(),
        onSuggestion = { bar.tapSuggestion(it.toUInt()) },
        onDeleteSuggestion = { bar.deleteSuggestion(it.toUInt()) },
        onImageSearch = bar::openImageSearch,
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
          searching?.let { AccountButton(it.account, onClick = account::tapped) }
        },
        filter = searching?.let { { SearchFilter(it.filter, search.handle) } },
      ) { barPadding ->
        ListContent(
          state,
          handle,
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
        val fabs = state.fabs
        FabLayout(
          icons = remember(fabs) { fabs.map { it.icon() } },
          expanded = state.fabsExpanded,
          hidden = delayedFabHidden(state.fabsHidden || searching?.bar?.expanded == true),
          onExpandedChange = handle::setFabsExpanded,
          onClick = { handle.fab(fabs[it]) },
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
          handle.pickToplist(it)
        },
      )
    } else if (searching != null) {
      QuickSearchSheet(
        sheet = searching.quick,
        visible = sheetOpen,
        onDismiss = { sheetOpen = false },
        search = search.handle,
        firstVisible = {
          if (state.layout.grid) staggered.firstVisibleItemIndex else grid.firstVisibleItemIndex
        },
      )
    }
    NoticeEffect(state.actions.notice, actions::dismissNotice)
    NoticeEffect(searching?.notice, search.handle::dismissNotice)
  }
  state.dialog?.let { ListDialogs(it, handle, labels) }
  state.actions.sheet?.let { ActionSheetDialog(it, actions, labels) }
  searching?.dialog?.let { SearchDialogs(it, search.handle, bar, labels) }
  searching?.let { AccountDialogs(it.account, account) }
}

/** The body of the list under the search bar's frame. */
@Composable
private fun ListContent(
  state: GalleryListSnapshot,
  list: GalleryListInterface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  RefreshableListBody(
    body = state.body,
    refreshing = state.refreshing,
    pullOffered = state.pullOffered,
    onRefresh = list::pull,
    onRetry = list::retry,
    padding = padding,
    failureWidth = FailureWidth,
    spinnerTag = LIST_SPINNER_TAG,
    failureTag = LIST_FAILURE_TAG,
  ) {
    Rows(state, list, padding, grid, staggered)
  }
}

/** The galleries in detail mode or in thumbnail mode. */
@Composable
private fun Rows(
  state: GalleryListSnapshot,
  list: GalleryListInterface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  val items = state.items
  GalleryItemsLayout(
    layout = state.layout,
    count = items.size,
    key = { items[it].gid },
    contentType = "gallery",
    footer = state.footer,
    onRetry = list::retry,
    owner = list,
    onShown = { list.itemShown(it.toUInt()) },
    prefetch = { list.prefetch(it.toUInt()) },
    scrollResets = state.scrollResets,
    listTag = LIST_TAG,
    padding = padding,
    grid = grid,
    staggered = staggered,
    detail = { index, height ->
      val item = items[index]
      GalleryListItem(
        data = item.card(grid = false),
        onClick = { list.openItem(index.toUInt()) },
        onLongClick = { list.longPress(index.toUInt()) },
        modifier = Modifier.height(height).testTag(galleryTag(index)),
      ) { thumbnail ->
        ThumbnailImage(item.thumbnail, thumbnail)
      }
    },
    thumbnail = { index, shapes ->
      val item = items[index]
      GalleryGridItem(
        data = item.card(grid = true),
        onClick = { list.openItem(index.toUInt()) },
        onLongClick = { list.longPress(index.toUInt()) },
        modifier = Modifier.testTag(galleryTag(index)),
      ) {
        GalleryGridThumbnail(item.thumbnail, item.thumbnailRatio, shapes)
      }
    },
  )
}
