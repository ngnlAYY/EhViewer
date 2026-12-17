package moe.tarsin.ehviewer.rust.ui.screen.favorites

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeGallery
import uniffi.ehviewer.AccountSnapshot
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.BarSnapshot
import uniffi.ehviewer.FavoritesDialog
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesItem
import uniffi.ehviewer.FavoritesSheetRow
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.ListLayout
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.ThumbnailKey

/** A fake favorite item for [index]. */
fun fakeFavoriteItem(
  index: Int,
  note: String? = if (index % 2 == 0) "Note $index" else null,
  checked: Boolean = false,
) = FavoritesItem(item = fakeGallery(index), note = note, checked = checked)

/** A fake favorites snapshot with [count] items. */
fun fakeFavoritesSnapshot(
  count: Int = 6,
  grid: Boolean = false,
  body: ListBody = if (count == 0) ListBody.Empty("No favorites") else ListBody.Rows,
  footer: ListFooter = ListFooter.Nothing,
  refreshing: Boolean = false,
  selecting: Boolean = false,
  fabs: List<FavoritesFab> =
    listOf(FavoritesFab.SHUFFLE, FavoritesFab.GO_TO, FavoritesFab.REFRESH, FavoritesFab.LAST_PAGE),
  fabsHidden: Boolean = false,
  fabsExpanded: Boolean = false,
  expanded: Boolean = false,
  searchText: String = "",
  suggestions: List<SuggestionRow> = emptyList(),
  sheet: List<FavoritesSheetRow> =
    listOf(
      FavoritesSheetRow(-1, "Local Favorites", "6", true),
      FavoritesSheetRow(0, "Favorites 0", "3", false),
      FavoritesSheetRow(1, "Favorites 1", "0", false),
    ),
  dialog: FavoritesDialog? = null,
  notice: String? = null,
  actions: ActionsSnapshot = ActionsSnapshot(null, null),
  account: AccountSnapshot = AccountSnapshot(true, null, null, null),
) =
  FavoritesSnapshot(
    title = "Favorites",
    searchHint = "Search favorites",
    bar =
      BarSnapshot(
        expanded = expanded,
        text = searchText,
        suggestions = suggestions,
        imageSearchOffered = searchText.isEmpty(),
      ),
    layout = ListLayout(grid = grid, thumbColumns = 3u, wideColumns = true, thumbSize = 40u),
    body = body,
    footer = footer,
    items = List(count) { fakeFavoriteItem(it) },
    refreshing = refreshing,
    keepOnRefresh = false,
    scrollResets = 0uL,
    searchBarResets = 0uL,
    selecting = selecting,
    drawerSwipe = !selecting,
    fabs = fabs,
    fabsHidden = fabsHidden,
    fabsExpanded = fabsExpanded,
    sheetTitle = "Collections",
    sheet = sheet,
    dialog = dialog,
    notice = notice,
    actions = actions,
    account = account,
  )

/** A favorites surface whose snapshot a test sets and whose inputs it records. */
class FakeFavoritesSurface(initial: FavoritesSnapshot? = fakeFavoritesSnapshot()) :
  FavoritesSurface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var prefetched: List<ThumbnailKey> = emptyList()

  override val snapshot: Flow<FavoritesSnapshot?>
    get() = state

  override fun prefetch(index: Int): List<ThumbnailKey> {
    calls += "prefetch:$index"
    return prefetched
  }

  override fun itemShown(index: Int) {
    calls += "shown:$index"
  }

  override fun retry() {
    calls += "retry"
  }

  override fun pull() {
    calls += "pull"
  }

  override fun tap(gid: Long) {
    calls += "tap:$gid"
  }

  override fun longPress(gid: Long) {
    calls += "long:$gid"
  }

  override fun pickCategory(category: Int) {
    calls += "category:$category"
  }

  override fun fab(fab: FavoritesFab) {
    calls += "fab:$fab"
  }

  override fun setFabsHidden(hidden: Boolean) {
    calls += "fabs-hidden:$hidden"
  }

  override fun setFabsExpanded(expanded: Boolean) {
    calls += "fabs-expanded:$expanded"
  }

  override fun setSearchExpanded(expanded: Boolean) {
    calls += "search-expanded:$expanded"
  }

  override fun setSearchText(text: String) {
    calls += "search-text:$text"
  }

  override fun submit(text: String) {
    calls += "submit:$text"
  }

  override fun tapSuggestion(row: Int) {
    calls += "suggestion:$row"
  }

  override fun deleteSuggestion(row: Int) {
    calls += "delete-suggestion:$row"
  }

  override fun answerSearchDelete(confirmed: Boolean) {
    calls += "search-delete:$confirmed"
  }

  override fun openImageSearch() {
    calls += "image-search"
  }

  override fun pickDate(date: String) {
    calls += "date:$date"
  }

  override fun confirmDelete() {
    calls += "confirm-delete"
  }

  override fun moveTo(row: Int) {
    calls += "move-to:$row"
  }

  override fun accountTapped() {
    calls += "account"
  }

  override fun signInConfirmed() {
    calls += "sign-in"
  }

  override fun resetLimits() {
    calls += "reset-limits"
  }

  override fun dismissAccountDialog() {
    calls += "dismiss-account-dialog"
  }

  override fun dismissAccountNotice() {
    calls += "dismiss-account-notice"
  }

  override fun cancelDialog() {
    calls += "cancel-dialog"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }

  override fun dismissSheetNotice() {
    calls += "dismiss-sheet-notice"
  }

  override fun pickDownloadLabel(row: Int, remember: Boolean) {
    calls += "download-label:$row:$remember"
  }

  override fun dismissSheet() {
    calls += "dismiss-sheet"
  }
}
