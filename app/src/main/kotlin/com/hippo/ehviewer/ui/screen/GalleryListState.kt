package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.screen.GalleryListAction
import com.hippo.ehviewer.bridge.screen.GalleryListCall
import com.hippo.ehviewer.bridge.screen.GalleryListEffect
import com.hippo.ehviewer.bridge.screen.GalleryListRequest
import com.hippo.ehviewer.bridge.screen.ListKeyword
import com.hippo.ehviewer.bridge.screen.nativeGalleryList
import com.hippo.ehviewer.bridge.screen.planGalleryList
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_TOPLIST
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/** Which title a list shows; the screen words it. */
internal enum class ListTitle {
  WHATS_HOT,
  ALL_TIME,
  PAST_YEAR,
  PAST_MONTH,
  YESTERDAY,
  TAG,
  UPLOADER,
  KEYWORD,
  APP_NAME,
  HOMEPAGE,
  SUBSCRIPTION,
  CATEGORY,
  NONE,
}

/** An action button a list offers. */
internal enum class ListFab {
  SHUFFLE,
  REFRESH,
  GO_TO,
  LAST_PAGE,
}

/** Why the page dialog keeps its input. */
internal enum class PageRejection {
  INVALID_NUMBER,
  OUT_OF_RANGE,
}

private val TITLES =
  mapOf(
    GalleryListEffect.TITLE_WHATS_HOT to ListTitle.WHATS_HOT,
    GalleryListEffect.TITLE_ALL_TIME to ListTitle.ALL_TIME,
    GalleryListEffect.TITLE_PAST_YEAR to ListTitle.PAST_YEAR,
    GalleryListEffect.TITLE_PAST_MONTH to ListTitle.PAST_MONTH,
    GalleryListEffect.TITLE_YESTERDAY to ListTitle.YESTERDAY,
    GalleryListEffect.TITLE_TAG to ListTitle.TAG,
    GalleryListEffect.TITLE_UPLOADER to ListTitle.UPLOADER,
    GalleryListEffect.TITLE_KEYWORD to ListTitle.KEYWORD,
    GalleryListEffect.TITLE_APP_NAME to ListTitle.APP_NAME,
    GalleryListEffect.TITLE_HOMEPAGE to ListTitle.HOMEPAGE,
    GalleryListEffect.TITLE_SUBSCRIPTION to ListTitle.SUBSCRIPTION,
    GalleryListEffect.TITLE_CATEGORY to ListTitle.CATEGORY,
    GalleryListEffect.NO_TITLE to ListTitle.NONE,
  )

private val FABS =
  mapOf(
    GalleryListEffect.OFFER_SHUFFLE to ListFab.SHUFFLE,
    GalleryListEffect.OFFER_REFRESH to ListFab.REFRESH,
    GalleryListEffect.OFFER_GO_TO to ListFab.GO_TO,
    GalleryListEffect.OFFER_LAST_PAGE to ListFab.LAST_PAGE,
  )

private fun String?.shape() =
  when {
    this == null -> null
    isEmpty() -> ListKeyword.EMPTY
    else -> ListKeyword.TEXT
  }

/**
 * The title of a list in [mode] with [keyword], [category] and [advancedSearch]; [appName] names
 * the home list after the app rather than "Homepage". Rust picks it
 * (`eh_domain::screen::gallery_list`).
 */
internal fun planListTitle(
  mode: Int,
  keyword: String?,
  category: Int,
  advancedSearch: Int,
  appName: Boolean,
  call: GalleryListCall = nativeGalleryList,
): ListTitle {
  val shape = keyword.shape()
  val request =
    GalleryListRequest(
      action = GalleryListAction.TITLE_SHOWN,
      mode = mode,
      keyword = shape,
      toplist = keyword.takeIf { mode == MODE_TOPLIST && shape == ListKeyword.TEXT },
      category = category,
      advancedSearch = advancedSearch,
      appName = appName,
    )
  val title = planGalleryList(request, call).singleOrNull()?.let(TITLES::get)
  return checkNotNull(title) { "Expected one gallery list title" }
}

/** The action buttons of a list in [mode], in the order they show. Rust picks them. */
internal fun planListFabs(mode: Int, call: GalleryListCall = nativeGalleryList): List<ListFab> =
  planGalleryList(GalleryListRequest(action = GalleryListAction.FAB_SHOWN, mode = mode), call).map {
    checkNotNull(FABS[it]) { "Unexpected gallery list button $it" }
  }

/**
 * What the gallery list's query needs Android for. Each method runs one effect Rust returned; none
 * decides anything.
 */
internal interface ListQuerySteps<Q> {
  /** Makes [value] the search's category. */
  fun rememberCategory(value: Int)

  /** Shows [keyword] in the search field. */
  fun showKeyword(keyword: String)

  /** Shows [keyword] quoted after `uploader:`. */
  fun showUploaderKeyword(keyword: String)

  /** Shows [keyword] wrapped as a tag. */
  fun showTagKeyword(keyword: String)

  /** Empties the search field. */
  fun clearSearchField()

  /** Remembers the toplist picked, by its [keyword]. */
  fun rememberToplist(keyword: String)

  /** Loads that toplist in place of the list's query. */
  fun loadToplist(keyword: String)

  /** Reloads the list. */
  fun refreshList()

  /** Shows the action button again. */
  fun showFab()

  /**
   * Starts a query for the search's [text] and filters, in the subscriptions when [subscription].
   */
  fun newQuery(text: String, subscription: Boolean): Q

  /** Loads [query] in place of the list's. */
  fun replaceQuery(query: Q)

  /** Waits for the search bar to close. */
  suspend fun awaitSearchBarClosed()

  /** Opens [query] as another list. */
  suspend fun openList(query: Q)

  /** Makes the list load from a random place. */
  fun shuffleRange()

  /** Makes the list load from the start. */
  fun resetRange()

  /**
   * Asks for a toplist page. [check] answers each confirmed input with why it was rejected, which
   * keeps the dialog open, or null to close it.
   */
  suspend fun askToplistPage(check: suspend (input: String) -> PageRejection?)

  /** Asks for a date; returns it as `yyyy-MM-dd`. */
  suspend fun pickDate(): String

  /** Makes the toplist load [page], counted from one. */
  fun goToToplistPage(page: Int)

  /** Makes the list load from [date]. */
  fun seekDate(date: String)

  /** Makes the toplist load its last page. */
  fun jumpToLastToplistPage()

  /** Makes the list load its oldest galleries. */
  fun jumpToOldest()
}

/**
 * Runs the gallery list's query steps, which Rust orders (`eh_domain::screen::gallery_list`): each
 * action is planned, its effects run in order on [steps], and an effect that reports what happened
 * has that report planned next. Taps without a coroutine start in [scope], the screen's, and run at
 * once until they first wait, as the original's handlers did; the action buttons' taps already run
 * in one.
 */
internal class GalleryListController<Q>(
  private val steps: ListQuerySteps<Q>,
  private val scope: CoroutineScope,
  private val call: GalleryListCall = nativeGalleryList,
) {
  /** What an action's effects act on. */
  private class Target<Q>(
    val keyword: String? = null,
    val category: Int = 0,
    val text: String = "",
    val closeSheet: () -> Unit = {},
  ) {
    var query: Q? = null
    var entered: Int? = null
    var page: Int? = null
    var rejected: PageRejection? = null
    var date: String? = null
  }

  /** The list shows a query in [mode] with [keyword] and [category]. */
  suspend fun queryShown(mode: Int, keyword: String?, category: Int) =
    run(
      GalleryListRequest(
        action = GalleryListAction.QUERY_SHOWN,
        mode = mode,
        keyword = keyword.shape(),
        category = category,
      ),
      Target(keyword = keyword, category = category),
    )

  /** The toplist named by [keyword] was picked in the side sheet, which [closeSheet] closes. */
  fun toplistPicked(keyword: String, closeSheet: () -> Unit) =
    start(
      GalleryListRequest(action = GalleryListAction.TOPLIST_PICKED),
      Target(keyword = keyword, closeSheet = closeSheet),
    )

  /** The search [text] was applied on a list in [mode]. */
  suspend fun searchApplied(text: String, mode: Int) =
    run(
      GalleryListRequest(action = GalleryListAction.SEARCH_APPLIED, mode = mode),
      Target(text = text),
    )

  /** The shuffle button. */
  suspend fun shuffleTapped() = run(GalleryListRequest(action = GalleryListAction.SHUFFLE_TAPPED))

  /** The refresh button. */
  suspend fun refreshTapped() = run(GalleryListRequest(action = GalleryListAction.REFRESH_TAPPED))

  /** The list was pulled down at its start. */
  fun listPulled() = start(GalleryListRequest(action = GalleryListAction.LIST_PULLED))

  /** The go-to button, on a list in [mode]. */
  suspend fun goToTapped(mode: Int) =
    run(GalleryListRequest(action = GalleryListAction.GO_TO_TAPPED, mode = mode))

  /** The last-page button, on a list in [mode]. */
  suspend fun lastPageTapped(mode: Int) =
    run(GalleryListRequest(action = GalleryListAction.LAST_PAGE_TAPPED, mode = mode))

  private fun start(request: GalleryListRequest, target: Target<Q> = Target()) {
    scope.launch(start = CoroutineStart.UNDISPATCHED) { run(request, target) }
  }

  /** Plans [first] and runs its effects in order; a report is planned next. */
  private suspend fun run(first: GalleryListRequest, target: Target<Q> = Target()) {
    var request: GalleryListRequest? = first
    while (request != null) {
      val current = request
      request = null
      for (effect in planGalleryList(current, call)) {
        request = step(effect, target)
        if (request != null) break
      }
    }
  }

  private suspend fun step(effect: GalleryListEffect, target: Target<Q>): GalleryListRequest? {
    when (effect) {
      GalleryListEffect.REMEMBER_CATEGORY -> steps.rememberCategory(target.category)
      GalleryListEffect.SHOW_KEYWORD -> steps.showKeyword(checkNotNull(target.keyword))
      GalleryListEffect.SHOW_UPLOADER_KEYWORD ->
        steps.showUploaderKeyword(checkNotNull(target.keyword))
      GalleryListEffect.SHOW_TAG_KEYWORD -> steps.showTagKeyword(checkNotNull(target.keyword))
      GalleryListEffect.CLEAR_SEARCH_FIELD -> steps.clearSearchField()
      GalleryListEffect.REMEMBER_TOPLIST -> steps.rememberToplist(checkNotNull(target.keyword))
      GalleryListEffect.LOAD_TOPLIST -> steps.loadToplist(checkNotNull(target.keyword))
      GalleryListEffect.REFRESH_LIST -> steps.refreshList()
      GalleryListEffect.SHOW_FAB -> steps.showFab()
      GalleryListEffect.CLOSE_SHEET -> target.closeSheet()
      GalleryListEffect.NEW_QUERY -> target.query = steps.newQuery(target.text, false)
      GalleryListEffect.NEW_SUBSCRIPTION_QUERY -> target.query = steps.newQuery(target.text, true)
      GalleryListEffect.REPLACE_QUERY -> steps.replaceQuery(queryOf(target))
      GalleryListEffect.AWAIT_SEARCH_BAR_CLOSED -> steps.awaitSearchBarClosed()
      GalleryListEffect.OPEN_LIST -> steps.openList(queryOf(target))
      GalleryListEffect.SHUFFLE_RANGE -> steps.shuffleRange()
      GalleryListEffect.RESET_RANGE -> steps.resetRange()
      GalleryListEffect.ASK_TOPLIST_PAGE -> {
        steps.askToplistPage { input -> pageEntered(input, target) }
        return GalleryListRequest(
          action = GalleryListAction.PAGE_CHOSEN,
          page = checkNotNull(target.page),
        )
      }
      GalleryListEffect.PICK_DATE -> {
        target.date = steps.pickDate()
        return GalleryListRequest(action = GalleryListAction.DATE_CHOSEN)
      }
      GalleryListEffect.REJECT_INVALID_NUMBER -> target.rejected = PageRejection.INVALID_NUMBER
      GalleryListEffect.REJECT_OUT_OF_RANGE -> target.rejected = PageRejection.OUT_OF_RANGE
      GalleryListEffect.ACCEPT_PAGE -> target.page = checkNotNull(target.entered)
      GalleryListEffect.GO_TO_TOPLIST_PAGE -> steps.goToToplistPage(checkNotNull(target.page))
      GalleryListEffect.SEEK_DATE -> steps.seekDate(checkNotNull(target.date))
      GalleryListEffect.JUMP_TO_LAST_TOPLIST_PAGE -> steps.jumpToLastToplistPage()
      GalleryListEffect.JUMP_TO_OLDEST -> steps.jumpToOldest()
      else -> error("$effect is not a step")
    }
    return null
  }

  private fun queryOf(target: Target<Q>): Q = checkNotNull(target.query) { "No new query" }

  /**
   * The page dialog's [input], parsed as the original did: rejected, or accepted and the dialog
   * closes.
   */
  private suspend fun pageEntered(input: String, target: Target<Q>): PageRejection? {
    val number = input.trim().toIntOrNull()
    target.entered = number
    target.rejected = null
    run(GalleryListRequest(action = GalleryListAction.PAGE_ENTERED, page = number), target)
    return target.rejected
  }
}
