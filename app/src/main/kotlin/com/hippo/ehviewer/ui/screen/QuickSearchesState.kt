package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.gallery.QuickSearchNameError
import com.hippo.ehviewer.bridge.screen.QuickSearchesAction
import com.hippo.ehviewer.bridge.screen.QuickSearchesCall
import com.hippo.ehviewer.bridge.screen.QuickSearchesEffect
import com.hippo.ehviewer.bridge.screen.QuickSearchesRequest
import com.hippo.ehviewer.bridge.screen.nativeQuickSearches
import com.hippo.ehviewer.bridge.screen.planQuickSearches
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * What the gallery list's quick search sheet needs Android for. Each method runs one effect Rust
 * returned; none decides anything.
 */
internal interface QuickSearchSheet<Q> {
  /** Loads the saved quick searches into the sheet. */
  suspend fun load()

  /** Says what a quick search keeps. */
  suspend fun showReadme()

  /** Says an image search cannot be a quick search. */
  suspend fun showImageSearchRefused()

  /** Checks the list's query and progress against the saved ones; returns the duplicate's name. */
  fun findDuplicate(): String?

  /** Names the duplicate. */
  suspend fun showDuplicate(name: String)

  /**
   * Asks for a name. [check] answers each confirmed input with why it was rejected, which keeps the
   * dialog open, or null once the quick search was added.
   */
  suspend fun askName(
    check: suspend (input: String, withProgress: Boolean) -> QuickSearchNameError?
  )

  /** Names the new quick search from [input]; returns why the name cannot be used. */
  fun name(input: String, withProgress: Boolean): QuickSearchNameError?

  /** Adds the named quick search to the database. */
  suspend fun insert()

  /** Adds it to the sheet. */
  fun append()

  /** Remembers the dialog's save-progress choice. */
  fun rememberSaveProgress(withProgress: Boolean)

  /** Asks whether to delete [item]; returns whether that was confirmed. */
  suspend fun confirmDelete(item: Q): Boolean

  /** Deletes [item] from the database. */
  suspend fun delete(item: Q)

  /** Renumbers the quick searches after the one at [index]. */
  fun renumber(index: Int)

  /** Removes the quick search at [index] from the sheet. */
  fun remove(index: Int)

  /** Opens [item] as another list. */
  fun openList(item: Q)

  /** Loads [item] in place of the list's query. */
  fun replaceList(item: Q)

  /** Reloads the list. */
  fun refreshList()

  /** Shows the floating button again. */
  fun showFab()

  /** Closes the sheet. */
  fun closeSheet()

  /** Saves the [rows] a drag moved. */
  fun saveOrder(rows: List<Q>)
}

/**
 * Runs the quick search sheet's steps, which Rust orders (`eh_domain::screen::quick_searches`):
 * each action is planned, its effects run in order on [sheet], and an effect that reports what
 * happened has that report planned next. Taps start in [scope], the screen's, and run at once until
 * they first wait, as the original's handlers did.
 */
internal class QuickSearchesController<Q>(
  private val sheet: QuickSearchSheet<Q>,
  private val scope: CoroutineScope,
  private val call: QuickSearchesCall = nativeQuickSearches,
) {
  /** What an action's effects act on. */
  private class Target<Q>(
    val item: Q? = null,
    val index: () -> Int = { -1 },
    val resetSwipe: suspend () -> Unit = {},
    val rows: List<Q> = emptyList(),
    val withProgress: Boolean = false,
  ) {
    var duplicate: String? = null
    var rejected: QuickSearchNameError? = null
  }

  /** The sheet was shown. */
  suspend fun sheetShown() = run(QuickSearchesRequest(action = QuickSearchesAction.SHEET_SHOWN))

  /** The sheet's help button. */
  fun readmeTapped() = start(QuickSearchesRequest(action = QuickSearchesAction.README_TAPPED))

  /** The sheet's add button, on a list in [mode]. */
  fun addTapped(mode: Int) =
    start(QuickSearchesRequest(action = QuickSearchesAction.ADD_TAPPED, mode = mode))

  /** [item], now at [index], was swiped away; returns once that was answered. */
  suspend fun deleteSwiped(item: Q, index: () -> Int, resetSwipe: suspend () -> Unit) =
    run(
      QuickSearchesRequest(action = QuickSearchesAction.DELETE_SWIPED),
      Target(item = item, index = index, resetSwipe = resetSwipe),
    )

  /** [item] was tapped, on a list in [mode]. */
  fun quickSearchTapped(item: Q, mode: Int) =
    start(
      QuickSearchesRequest(action = QuickSearchesAction.QUICK_SEARCH_TAPPED, mode = mode),
      Target(item = item),
    )

  /** A drag ended, having moved [rows]. */
  fun dragStopped(rows: List<Q>) =
    start(
      QuickSearchesRequest(action = QuickSearchesAction.DRAG_STOPPED, changed = rows.isNotEmpty()),
      Target(rows = rows),
    )

  private fun start(request: QuickSearchesRequest, target: Target<Q> = Target()) {
    scope.launch(start = CoroutineStart.UNDISPATCHED) { run(request, target) }
  }

  /** Plans [first] and runs its effects in order; a report is planned next. */
  private suspend fun run(first: QuickSearchesRequest, target: Target<Q> = Target()) {
    var request: QuickSearchesRequest? = first
    while (request != null) {
      val current = request
      request = null
      for (effect in planQuickSearches(current, call)) {
        request = step(effect, target)
        if (request != null) break
      }
    }
  }

  private suspend fun step(effect: QuickSearchesEffect, target: Target<Q>): QuickSearchesRequest? {
    when (effect) {
      QuickSearchesEffect.LOAD_QUICK_SEARCHES -> sheet.load()
      QuickSearchesEffect.SHOW_README -> sheet.showReadme()
      QuickSearchesEffect.SHOW_IMAGE_SEARCH_REFUSED -> sheet.showImageSearchRefused()
      QuickSearchesEffect.CHECK_DUPLICATE -> {
        val duplicate = sheet.findDuplicate()
        return QuickSearchesRequest(
            action = QuickSearchesAction.DUPLICATE_CHECKED,
            duplicate = duplicate != null,
          )
          .also { if (duplicate != null) target.duplicate = duplicate }
      }
      QuickSearchesEffect.SHOW_DUPLICATE -> sheet.showDuplicate(checkNotNull(target.duplicate))
      QuickSearchesEffect.ASK_NAME -> sheet.askName(::nameChecked)
      QuickSearchesEffect.REJECT_EMPTY_NAME -> target.rejected = QuickSearchNameError.EMPTY
      QuickSearchesEffect.REJECT_TAKEN_NAME -> target.rejected = QuickSearchNameError.DUPLICATE
      QuickSearchesEffect.INSERT_QUICK_SEARCH -> sheet.insert()
      QuickSearchesEffect.APPEND_QUICK_SEARCH -> sheet.append()
      QuickSearchesEffect.REMEMBER_SAVE_PROGRESS -> sheet.rememberSaveProgress(target.withProgress)
      QuickSearchesEffect.CONFIRM_DELETE ->
        return QuickSearchesRequest(
          action = QuickSearchesAction.DELETE_ANSWERED,
          confirmed = sheet.confirmDelete(checkNotNull(target.item)),
        )
      QuickSearchesEffect.DELETE_QUICK_SEARCH -> sheet.delete(checkNotNull(target.item))
      QuickSearchesEffect.RENUMBER_QUICK_SEARCHES -> sheet.renumber(target.index())
      QuickSearchesEffect.REMOVE_QUICK_SEARCH -> sheet.remove(target.index())
      QuickSearchesEffect.RESET_SWIPE -> target.resetSwipe()
      QuickSearchesEffect.OPEN_LIST -> sheet.openList(checkNotNull(target.item))
      QuickSearchesEffect.REPLACE_LIST -> sheet.replaceList(checkNotNull(target.item))
      QuickSearchesEffect.REFRESH_LIST -> sheet.refreshList()
      QuickSearchesEffect.SHOW_FAB -> sheet.showFab()
      QuickSearchesEffect.CLOSE_SHEET -> sheet.closeSheet()
      QuickSearchesEffect.SAVE_ORDER -> sheet.saveOrder(target.rows)
    }
    return null
  }

  /** The name dialog's [input]: rejected, or added and the dialog closes. */
  private suspend fun nameChecked(input: String, withProgress: Boolean): QuickSearchNameError? {
    val problem = sheet.name(input, withProgress)
    val target = Target<Q>(withProgress = withProgress)
    run(
      QuickSearchesRequest(
        action = QuickSearchesAction.NAME_CHECKED,
        empty = problem == QuickSearchNameError.EMPTY,
        taken = problem == QuickSearchNameError.DUPLICATE,
      ),
      target,
    )
    return target.rejected
  }
}
