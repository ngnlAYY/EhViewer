package moe.tarsin.ehviewer.rust.ui.screen.list

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.ListSearchSnapshot

/**
 * What the search of a gallery list reads of the handle of its entry and the inputs it sends: the
 * bar with its suggestions, the filter, the quick search sheet and the account button. The snapshot
 * is Rust's; it is read again whenever the entry's view data changed.
 */
interface ListSearchSurface {
  /** The search as Rust shows it now; null when the entry left the stack. */
  val snapshot: Flow<ListSearchSnapshot?>

  /** The bar expanded or collapsed. */
  fun setExpanded(expanded: Boolean)

  /** The field's text changed. */
  fun textChanged(text: String)

  /** The keyboard's search action with the field's text. */
  fun submit(text: String)

  /** The suggestion at [row] was tapped. */
  fun tapSuggestion(row: Int)

  /** The delete button of the recorded search at [row] was tapped. */
  fun deleteSuggestion(row: Int)

  /** The answer to the question whether to delete a recorded search. */
  fun answerSearchDelete(confirmed: Boolean)

  /** The image search button. */
  fun openImageSearch()

  /** A category chip was tapped. */
  fun toggleCategory(category: Int)

  /** A language was picked: the menu's index less one. */
  fun setLanguage(language: Int)

  /** A minimum rating was picked, by its index in the menu. */
  fun setRating(index: Int)

  /** An advanced option's chip was tapped. */
  fun toggleAdvanced(option: AdvancedOption)

  /** The page range chip was tapped. */
  fun openPageRange()

  /** The page range dialog's numbers changed. */
  fun editPageRange(from: Int, to: Int)

  /** The page range dialog was confirmed. */
  fun submitPageRange()

  /** The quick search sheet was shown. */
  fun quickSheetShown()

  /** The sheet's help button. */
  fun quickHelp()

  /** The sheet's add button, while the gallery at [firstVisible] is the first the list shows. */
  fun quickAdd(firstVisible: Int)

  /** The name dialog's input. */
  fun submitQuickName(input: String, saveProgress: Boolean)

  /** The quick search at [index] was swiped away. */
  fun quickSwiped(index: Int)

  /** The answer to the question whether to delete the swiped quick search. */
  fun answerQuickDelete(confirmed: Boolean)

  /** The quick search at [index] was tapped. */
  fun quickTapped(index: Int)

  /** A drag moved the quick search at [from] to [to]. */
  fun quickMoved(from: Int, to: Int)

  /** A dialog of the search was cancelled. */
  fun cancelDialog()

  /** The message of the search was shown. */
  fun dismissNotice()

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
}

/** The inputs of the account button's dialogs of this search. */
internal fun ListSearchSurface.accountActions() =
  AccountActions(
    dismissDialog = ::dismissAccountDialog,
    resetLimits = ::resetLimits,
    signInConfirmed = ::signInConfirmed,
    dismissNotice = ::dismissAccountNotice,
  )
