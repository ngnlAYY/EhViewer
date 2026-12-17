package moe.tarsin.ehviewer.rust.ui.screen.favorites

import kotlinx.coroutines.flow.Flow
import moe.tarsin.ehviewer.rust.ui.component.gallery.DownloadLabelSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.AccountActions
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.ThumbnailKey

/**
 * What the favorites screen reads of the handle of its entry and the inputs it sends. The snapshot
 * is Rust's: it is read again whenever the entry's view data changed.
 */
interface FavoritesSurface : DownloadLabelSurface {
  /** The screen as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<FavoritesSnapshot?>

  /** The thumbnails around the favorite at [index], to warm while it shows. */
  fun prefetch(index: Int): List<ThumbnailKey>

  /** The favorite at [index] shows. */
  fun itemShown(index: Int)

  /** The retry button or the tap of a failed load. */
  fun retry()

  /** The list was pulled down. */
  fun pull()

  /** The favorite of the gallery [gid] was tapped. */
  fun tap(gid: Long)

  /** The favorite of the gallery [gid] was long-pressed. */
  fun longPress(gid: Long)

  /** The category [category] (its number) was picked in the sheet. */
  fun pickCategory(category: Int)

  /** An action button was tapped. */
  fun fab(fab: FavoritesFab)

  /** Hides or shows the action buttons. */
  fun setFabsHidden(hidden: Boolean)

  /** Opens or closes the action buttons' menu. */
  fun setFabsExpanded(expanded: Boolean)

  /** The search field's text changed. */
  fun setSearchText(text: String)

  /** The keyboard's search action with the field's text. */
  fun submit(text: String)

  /** The suggestion at [row] was tapped. */
  fun tapSuggestion(row: Int)

  /** The delete button of the recorded search at [row] was tapped. */
  fun deleteSuggestion(row: Int)

  /** The answer to the question whether to delete a recorded search. */
  fun answerSearchDelete(confirmed: Boolean)

  /** The search bar opened or closed. */
  fun setSearchExpanded(expanded: Boolean)

  /** The image search button of the search bar. */
  fun openImageSearch()

  /** The date dialog's pick, as `yyyy-MM-dd`. */
  fun pickDate(date: String)

  /** The delete question was confirmed. */
  fun confirmDelete()

  /** Row [row] of the move dialog was picked. */
  fun moveTo(row: Int)

  /** The account button was tapped. */
  fun accountTapped()

  /** The sign-in question's button. */
  fun signInConfirmed()

  /** The reset button of the limits dialog. */
  fun resetLimits()

  /** The account dialog was dismissed. */
  fun dismissAccountDialog()

  /** The message of the account button was shown. */
  fun dismissAccountNotice()

  /** The dialog was cancelled. */
  fun cancelDialog()

  /** The message was shown. */
  fun dismissNotice()

  /** The message of the selection's download was shown. */
  fun dismissSheetNotice()
}

/** The inputs of the account button's dialogs of this screen. */
internal fun FavoritesSurface.accountActions() =
  AccountActions(
    dismissDialog = ::dismissAccountDialog,
    resetLimits = ::resetLimits,
    signInConfirmed = ::signInConfirmed,
    dismissNotice = ::dismissAccountNotice,
  )
