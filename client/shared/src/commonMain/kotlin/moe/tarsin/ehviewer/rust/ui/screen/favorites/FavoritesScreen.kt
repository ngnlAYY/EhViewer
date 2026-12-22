package moe.tarsin.ehviewer.rust.ui.screen.favorites

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.CheckedItem
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.DateDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.RefreshableListBody
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.SideSheet
import moe.tarsin.ehviewer.rust.ui.component.SideSheetRow
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.DownloadLabelDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.FailureWidth
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridThumbnail
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryItemsLayout
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.MarginVertical
import moe.tarsin.ehviewer.rust.ui.component.gallery.card
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.screen.list.AccountButton
import moe.tarsin.ehviewer.rust.ui.screen.list.AccountDialogs
import moe.tarsin.ehviewer.rust.ui.screen.list.MENU_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.toSuggestions
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.EntryAccountInterface
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.FavoritesDialog
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesItem
import uniffi.ehviewer.FavoritesScreenInterface
import uniffi.ehviewer.FavoritesSheetRow
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.ListBody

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
 * state is the snapshot of [view]; the search bar's inputs go to [bar], the account button's to
 * [account] and the action sheet's to [actions]. [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun FavoritesScreen(
  view: EntryView<FavoritesScreenInterface, FavoritesSnapshot>,
  bar: EntrySearchInterface,
  account: EntryAccountInterface,
  actions: EntryActionsInterface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val state = view.shown() ?: return
  val handle = view.handle
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fabsHidden, handle::setFabsHidden)
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, state.bar.text, bar::setText)
  val offset = rememberSearchBarOffset()
  LaunchedEffect(state.body, state.refreshing, state.searchBarResets) {
    if (state.body == ListBody.Spinner || state.refreshing || state.searchBarResets > 0u) {
      offset.reset()
    }
  }
  val grid = rememberLazyGridState()
  val staggered = rememberLazyStaggeredGridState()
  Box(modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().animatedBlur(sheetOpen)) {
      SearchBarScreen(
        state = field,
        title = state.title,
        hint = state.searchHint,
        expanded = state.bar.expanded,
        onExpandedChange = bar::setExpanded,
        onSearch = bar::submit,
        onMenu = onMenu,
        suggestions = state.bar.suggestions.toSuggestions(),
        onSuggestion = { bar.tapSuggestion(it.toUInt()) },
        onDeleteSuggestion = { bar.deleteSuggestion(it.toUInt()) },
        onImageSearch = bar::openImageSearch,
        modifier = Modifier.fillMaxSize(),
        offset = offset,
        menuModifier = Modifier.testTag(MENU_BUTTON_TAG),
        trailing = {
          IconButton(
            onClick = {
              sheetOpen = true
              handle.sheetOpened()
            },
            modifier = Modifier.testTag(FAVORITES_SHEET_BUTTON_TAG),
          ) {
            Icon(EhIcons.FolderSpecial, contentDescription = state.sheetTitle)
          }
          AccountButton(state.account, onClick = account::tapped)
        },
      ) { barPadding ->
        FavoritesContent(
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
      val fabs = state.fabs
      FabLayout(
        icons = remember(fabs) { fabs.map { it.icon() } },
        expanded = state.fabsExpanded,
        hidden = delayedFabHidden(state.fabsHidden, state.selecting),
        onExpandedChange = handle::setFabsExpanded,
        onClick = { handle.fab(fabs[it]) },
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
        handle.pickCategory(it)
      },
    )
    NoticeEffect(state.notice, handle::dismissNotice)
    NoticeEffect(state.actions.notice, actions::dismissNotice)
  }
  state.dialog?.let { FavoritesDialogs(it, handle, bar, labels) }
  (state.actions.sheet as? ActionSheet.DownloadLabel)?.let { DownloadLabelDialog(it, actions) }
  AccountDialogs(state.account, account)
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
        SideSheetRow(
          text = row.name,
          selected = row.selected,
          modifier =
            Modifier.clip(CardDefaults.shape)
              .clickable { onPick(row.category) }
              .testTag(favoritesCategoryTag(row.category)),
          trailing = { Text(row.count, style = MaterialTheme.typography.bodyLarge) },
        )
      }
    }
  }
}

/** The date, delete, move and search delete questions of the screen. */
@Composable
private fun FavoritesDialogs(
  dialog: FavoritesDialog,
  favorites: FavoritesScreenInterface,
  bar: EntrySearchInterface,
  labels: DialogLabels,
) {
  when (dialog) {
    is FavoritesDialog.Date ->
      DateDialog(
        dialog.title,
        dialog.firstDay..dialog.lastDay,
        labels,
        onPick = favorites::pickDate,
        onCancel = favorites::cancelDialog,
      )
    is FavoritesDialog.ConfirmDelete ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        onConfirm = favorites::confirmDelete,
        onDismiss = favorites::cancelDialog,
        title = dialog.title,
        confirmModifier = Modifier.testTag(FAVORITES_DELETE_CONFIRM_TAG),
      )
    is FavoritesDialog.Move ->
      SelectItemDialog(
        rows = dialog.rows,
        onDismissRequest = favorites::cancelDialog,
        onPick = { favorites.moveTo(it.toUInt()) },
        rowTag = ::choiceTag,
        title = dialog.title,
      )
    is FavoritesDialog.DeleteSearch ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = dialog.confirm,
        dismissText = labels.dismiss,
        onConfirm = { bar.answerDelete(true) },
        onDismiss = { bar.answerDelete(false) },
        confirmModifier = Modifier.testTag(FAVORITES_DELETE_CONFIRM_TAG),
      )
  }
}

/** The body of the list under the search bar's frame. */
@Composable
private fun FavoritesContent(
  state: FavoritesSnapshot,
  favorites: FavoritesScreenInterface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  RefreshableListBody(
    body = state.body,
    refreshing = state.refreshing,
    pullOffered = true,
    onRefresh = favorites::pull,
    onRetry = favorites::retry,
    padding = padding,
    failureWidth = FailureWidth,
    spinnerTag = FAVORITES_SPINNER_TAG,
    failureTag = FAVORITES_FAILURE_TAG,
    wrapEmptyInSurface = true,
  ) {
    Favorites(state, favorites, padding, grid, staggered)
  }
}

/** The favorites in detail mode or in thumbnail mode. */
@Composable
private fun Favorites(
  state: FavoritesSnapshot,
  favorites: FavoritesScreenInterface,
  padding: PaddingValues,
  grid: LazyGridState,
  staggered: LazyStaggeredGridState,
) {
  val items = state.items
  GalleryItemsLayout(
    layout = state.layout,
    count = items.size,
    key = { items[it].item.gid },
    contentType = "favorite",
    footer = state.footer,
    onRetry = favorites::retry,
    owner = favorites,
    onShown = { favorites.itemShown(it.toUInt()) },
    prefetch = { favorites.prefetch(it.toUInt()) },
    scrollResets = state.scrollResets,
    listTag = FAVORITES_LIST_TAG,
    padding = padding,
    grid = grid,
    staggered = staggered,
    detail = { index, height ->
      val favorite = items[index]
      CheckedItem(
        checked = favorite.checked,
        modifier = itemAnimation().testTag(favoriteTag(index)),
        markModifier = Modifier.testTag(FAVORITE_CHECK_TAG),
      ) { source ->
        GalleryListItem(
          data = favorite.card(grid = false),
          onClick = { favorites.tap(favorite.item.gid) },
          onLongClick = { favorites.longPress(favorite.item.gid) },
          modifier = Modifier.height(height),
          interactionSource = source,
        ) { thumbnail ->
          ThumbnailImage(favorite.item.thumbnail, thumbnail)
        }
      }
    },
    thumbnail = { index, shapes ->
      val favorite = items[index]
      CheckedItem(
        checked = favorite.checked,
        modifier = itemAnimation().testTag(favoriteTag(index)),
        markModifier = Modifier.testTag(FAVORITE_CHECK_TAG),
      ) { source ->
        GalleryGridItem(
          data = favorite.card(grid = true),
          onClick = { favorites.tap(favorite.item.gid) },
          onLongClick = { favorites.longPress(favorite.item.gid) },
          interactionSource = source,
        ) {
          GalleryGridThumbnail(favorite.item.thumbnail, favorite.item.thumbnailRatio, shapes)
        }
      }
    },
  )
}
