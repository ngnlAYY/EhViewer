package moe.tarsin.ehviewer.rust.ui.screen.favorites

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.LocalTip
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.CheckedItem
import moe.tarsin.ehviewer.rust.ui.component.DateDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.Footer
import moe.tarsin.ehviewer.rust.ui.component.RefreshableListBody
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.DownloadLabelDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.FailureWidth
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GridInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.ITEM_HEIGHT_FACTOR
import moe.tarsin.ehviewer.rust.ui.component.gallery.MarginVertical
import moe.tarsin.ehviewer.rust.ui.component.gallery.MinimumItemHeight
import moe.tarsin.ehviewer.rust.ui.component.gallery.NarrowColumn
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MAX
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MIN
import moe.tarsin.ehviewer.rust.ui.component.gallery.WideColumn
import moe.tarsin.ehviewer.rust.ui.component.gallery.card
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.screen.list.AccountButton
import moe.tarsin.ehviewer.rust.ui.screen.list.AccountDialogs
import moe.tarsin.ehviewer.rust.ui.screen.list.MENU_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.FavoritesDialog
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesItem
import uniffi.ehviewer.FavoritesSheetRow
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFooter

/** The test tag of the list's scrolling layout. */
const val FAVORITES_LIST_TAG = "favorites-list"

/** The test tag of the favorite at [index]. */
fun favoriteTag(index: Int): String = "favorite-$index"

/** The test tag of the button that opens the category sheet. */
const val FAVORITES_SHEET_BUTTON_TAG = "favorites-sheet-button"

/** The test tag of the row of the category [category] in the sheet. */
fun favoritesCategoryTag(category: Int): String = "favorites-category-$category"

/** The test tag of the confirm button of the delete question. */
const val FAVORITES_DELETE_CONFIRM_TAG = "favorites-delete-confirm"

/** The test tag of the selection mark of a favorite. */
const val FAVORITE_CHECK_TAG = "favorite-check"

/** The test tag of the list's spinner. */
const val FAVORITES_SPINNER_TAG = "favorites-spinner"

/** The test tag of the list's failure tip. */
const val FAVORITES_FAILURE_TAG = "favorites-failure"

private fun FavoritesFab.icon() =
  when (this) {
    FavoritesFab.SHUFFLE -> EhIcons.Shuffle
    FavoritesFab.GO_TO -> EhIcons.GoTo
    FavoritesFab.REFRESH -> Icons.Default.Refresh
    FavoritesFab.LAST_PAGE -> EhIcons.LastPage
    FavoritesFab.SELECT_ALL -> EhIcons.DoneAll
    FavoritesFab.DOWNLOAD -> EhIcons.Download
    FavoritesFab.DELETE -> Icons.Default.Delete
    FavoritesFab.MOVE -> EhIcons.DriveFileMove
  }

/** A favorite as the gallery card shows it: the note stands where a list shows the favorite. */
private fun FavoritesItem.card(grid: Boolean) =
  item.card(grid).copy(favorite = !grid && note != null, favoriteText = note, favoriteNote = true)

/**
 * The favorites of an entry: the search bar over the favorites in detail or thumbnail mode, with
 * the pull to refresh, the action buttons, the category sheet, the selection and the dialogs. The
 * state is the [surface]'s snapshot; [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun FavoritesScreen(
  surface: FavoritesSurface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val snapshot by surface.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fabsHidden, surface::setFabsHidden)
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, state.bar.text, surface::setSearchText)
  val offset = rememberSearchBarOffset()
  LaunchedEffect(state.body, state.refreshing, state.searchBarResets) {
    if (state.body == ListBody.Spinner || state.refreshing || state.searchBarResets > 0u) {
      offset.reset()
    }
  }
  val grid = rememberLazyGridState()
  val staggered = rememberLazyStaggeredGridState()
  val tip = LocalTip.current
  Box(modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().animatedBlur(sheetOpen)) {
      SearchBarScreen(
        state = field,
        title = state.title,
        hint = state.searchHint,
        expanded = state.bar.expanded,
        onExpandedChange = surface::setSearchExpanded,
        onSearch = surface::submit,
        onMenu = onMenu,
        suggestions = state.bar.suggestions.shown(),
        onSuggestion = surface::tapSuggestion,
        onDeleteSuggestion = surface::deleteSuggestion,
        onImageSearch = surface::openImageSearch,
        modifier = Modifier.fillMaxSize(),
        offset = offset,
        menuModifier = Modifier.testTag(MENU_BUTTON_TAG),
        trailing = {
          IconButton(
            onClick = { sheetOpen = true },
            modifier = Modifier.testTag(FAVORITES_SHEET_BUTTON_TAG),
          ) {
            Icon(EhIcons.FolderSpecial, contentDescription = state.sheetTitle)
          }
          AccountButton(state.account, onClick = surface::accountTapped)
        },
      ) { barPadding ->
        FavoritesContent(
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
      FabLayout(
        icons = state.fabs.map { it.icon() },
        expanded = state.fabsExpanded,
        hidden = delayedFabHidden(state.fabsHidden, state.selecting),
        onExpandedChange = surface::setFabsExpanded,
        onClick = { surface.fab(state.fabs[it]) },
        modifier = Modifier.align(Alignment.BottomEnd).padding(navigation).snackbarPadding(),
        closesOnTapOutside = !state.selecting,
      )
    }
    CategorySheet(
      title = state.sheetTitle,
      rows = state.sheet,
      visible = sheetOpen,
      onDismiss = { sheetOpen = false },
      onPick = {
        sheetOpen = false
        surface.pickCategory(it)
      },
    )
    NoticeEffect(state.notice, surface::dismissNotice)
    NoticeEffect(state.actions.notice, surface::dismissSheetNotice)
  }
  state.dialog?.let { FavoritesDialogs(it, surface, labels) }
  (state.actions.sheet as? ActionSheet.DownloadLabel)?.let { DownloadLabelDialog(it, surface) }
  AccountDialogs(state.account, surface.accountActions(), labels, tip)
}

/** The side sheet that picks the category: the local favorites and the cloud categories. */
@Composable
private fun CategorySheet(
  title: String,
  rows: List<FavoritesSheetRow>,
  visible: Boolean,
  onDismiss: () -> Unit,
  onPick: (Int) -> Unit,
) {
  SideSheet(visible = visible, onDismissRequest = onDismiss) {
    EhDrawerTopAppBar(title)
    Column(
      Modifier.verticalScroll(rememberScrollState())
        .padding(horizontal = 4.dp)
        .windowInsetsPadding(WindowInsets.systemBars.only(WindowInsetsSides.Bottom))
    ) {
      for (row in rows) {
        ListItem(
          headlineContent = { Text(row.name) },
          trailingContent = { Text(row.count, style = MaterialTheme.typography.bodyLarge) },
          modifier =
            Modifier.clip(CardDefaults.shape)
              .clickable { onPick(row.category) }
              .testTag(favoritesCategoryTag(row.category)),
          colors =
            if (row.selected) {
              ListItemDefaults.colors(
                containerColor = MaterialTheme.colorScheme.secondaryContainer,
                headlineColor = MaterialTheme.colorScheme.onSecondaryContainer,
                trailingIconColor = MaterialTheme.colorScheme.onSecondaryContainer,
              )
            } else {
              ListItemDefaults.colors(containerColor = DrawerDefaults.modalContainerColor)
            },
        )
      }
    }
  }
}

/** The date, delete, move and search delete questions of the screen. */
@Composable
private fun FavoritesDialogs(
  dialog: FavoritesDialog,
  surface: FavoritesSurface,
  labels: DialogLabels,
) {
  when (dialog) {
    is FavoritesDialog.Date ->
      DateDialog(
        dialog.title,
        dialog.firstDay..dialog.lastDay,
        labels,
        onPick = surface::pickDate,
        onCancel = surface::cancelDialog,
      )
    is FavoritesDialog.ConfirmDelete ->
      EhAlertDialog(
        onDismissRequest = surface::cancelDialog,
        onConfirm = surface::confirmDelete,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        title = dialog.title,
        confirmModifier = Modifier.testTag(FAVORITES_DELETE_CONFIRM_TAG),
      ) {
        Text(dialog.message)
      }
    is FavoritesDialog.Move ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = surface::cancelDialog,
        onPick = surface::moveTo,
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is FavoritesDialog.DeleteSearch ->
      EhAlertDialog(
        onDismissRequest = { surface.answerSearchDelete(false) },
        onConfirm = { surface.answerSearchDelete(true) },
        confirmText = dialog.confirm,
        dismissText = labels.dismiss,
        confirmModifier = Modifier.testTag(FAVORITES_DELETE_CONFIRM_TAG),
      ) {
        Text(dialog.message)
      }
  }
}

/** The body of the list under the search bar's frame. */
@Composable
private fun FavoritesContent(
  state: FavoritesSnapshot,
  surface: FavoritesSurface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  RefreshableListBody(
    body = state.body,
    refreshing = state.refreshing,
    pullOffered = true,
    onRefresh = surface::pull,
    onRetry = surface::retry,
    padding = padding,
    failureWidth = FailureWidth,
    spinnerTag = FAVORITES_SPINNER_TAG,
    failureTag = FAVORITES_FAILURE_TAG,
    wrapEmptyInSurface = true,
  ) {
    Favorites(state, surface, padding, grid, staggered)
  }
}

/** The favorites in detail mode or in thumbnail mode. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Favorites(
  state: FavoritesSnapshot,
  surface: FavoritesSurface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  val layout = state.layout
  val density = LocalDensity.current
  val loader = LocalThumbnailLoader.current
  val items = state.items
  val currentCount by rememberUpdatedState(items.size)
  val itemHeight: Dp =
    with(density) {
      (layout.thumbSize.toInt().toDp() * ITEM_HEIGHT_FACTOR).coerceAtLeast(MinimumItemHeight)
    }
  val footer = state.footer
  val retry = surface::retry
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
      listModifier = Modifier.testTag(FAVORITES_LIST_TAG),
      modifier = Modifier.fillMaxSize(),
      state = grid,
      contentPadding = padding,
      verticalArrangement = Arrangement.spacedBy(DetailInterval),
      horizontalArrangement = Arrangement.spacedBy(DetailInterval),
    ) {
      items(items.size, key = { items[it].item.gid }, contentType = { "favorite" }) { index ->
        val favorite = items[index]
        CheckedItem(
          checked = favorite.checked,
          modifier = itemAnimation().testTag(favoriteTag(index)),
          markModifier = Modifier.testTag(FAVORITE_CHECK_TAG),
        ) { source ->
          GalleryListItem(
            data = favorite.card(grid = false),
            onClick = { surface.tap(favorite.item.gid) },
            onLongClick = { surface.longPress(favorite.item.gid) },
            modifier = Modifier.height(itemHeight),
            interactionSource = source,
          ) { thumbnail ->
            ThumbnailImage(favorite.item.thumbnail, thumbnail.fillMaxHeight())
          }
        }
      }
      if (footer != ListFooter.Nothing) {
        item(key = "footer", contentType = "footer", span = { GridItemSpan(maxLineSpan) }) {
          Footer(footer, retry)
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
      listModifier = Modifier.testTag(FAVORITES_LIST_TAG),
      modifier = Modifier.fillMaxSize(),
      state = staggered,
      contentPadding = padding,
      verticalItemSpacing = GridInterval,
      horizontalArrangement = Arrangement.spacedBy(GridInterval),
    ) {
      items(items.size, key = { items[it].item.gid }, contentType = { "favorite" }) { index ->
        val favorite = items[index]
        CheckedItem(
          checked = favorite.checked,
          modifier = itemAnimation().testTag(favoriteTag(index)),
          markModifier = Modifier.testTag(FAVORITE_CHECK_TAG),
        ) { source ->
          GalleryGridItem(
            data = favorite.card(grid = true),
            onClick = { surface.tap(favorite.item.gid) },
            onLongClick = { surface.longPress(favorite.item.gid) },
            interactionSource = source,
          ) {
            ThumbnailImage(
              favorite.item.thumbnail,
              Modifier.fillMaxWidth()
                .aspectRatio(favorite.item.thumbnailRatio.coerceIn(RATIO_MIN, RATIO_MAX)),
            )
          }
        }
      }
      if (footer != ListFooter.Nothing) {
        item(key = "footer", contentType = "footer", span = StaggeredGridItemSpan.FullLine) {
          Footer(footer, retry)
        }
      }
    }
  }
}
