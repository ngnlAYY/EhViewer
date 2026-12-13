package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.bridge.gallery.FavoriteBatchPlan
import com.hippo.ehviewer.bridge.gallery.planFavoriteBatch
import com.hippo.ehviewer.bridge.gallery.selectedBulkFavoriteDestination
import com.hippo.ehviewer.bridge.screen.FavoritesAction
import com.hippo.ehviewer.bridge.screen.FavoritesCall
import com.hippo.ehviewer.bridge.screen.FavoritesEffect
import com.hippo.ehviewer.bridge.screen.FavoritesRequest
import com.hippo.ehviewer.bridge.screen.nativeFavorites
import com.hippo.ehviewer.bridge.screen.planFavorites
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_ALL
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/** What the favourites are named after. */
internal enum class FavoritesName {
  LOCAL,
  CLOUD,
  CATEGORY,
}

/** An action button the favourites offer. */
internal enum class FavoritesFab {
  SHUFFLE,
  GO_TO,
  REFRESH,
  LAST_PAGE,
  SELECT_ALL,
  DOWNLOAD,
  DELETE,
  MOVE,
}

/**
 * How the favourites show a query: the [name] the title uses, with the keyword when [withKeyword];
 * whether the search bar comes back into view ([showSearchBar]), the search runs on the device
 * ([searchLocally]) and the list keeps its place when it reloads ([keepPlaceOnRefresh]).
 */
internal class FavoritesHeading(
  val name: FavoritesName,
  val withKeyword: Boolean,
  val showSearchBar: Boolean,
  val searchLocally: Boolean,
  val keepPlaceOnRefresh: Boolean,
)

private val NAMES =
  mapOf(
    FavoritesEffect.NAME_LOCAL to FavoritesName.LOCAL,
    FavoritesEffect.NAME_CLOUD to FavoritesName.CLOUD,
    FavoritesEffect.NAME_CATEGORY to FavoritesName.CATEGORY,
  )

private val FABS =
  mapOf(
    FavoritesEffect.OFFER_SHUFFLE to FavoritesFab.SHUFFLE,
    FavoritesEffect.OFFER_GO_TO to FavoritesFab.GO_TO,
    FavoritesEffect.OFFER_REFRESH to FavoritesFab.REFRESH,
    FavoritesEffect.OFFER_LAST_PAGE to FavoritesFab.LAST_PAGE,
    FavoritesEffect.OFFER_SELECT_ALL to FavoritesFab.SELECT_ALL,
    FavoritesEffect.OFFER_DOWNLOAD to FavoritesFab.DOWNLOAD,
    FavoritesEffect.OFFER_DELETE to FavoritesFab.DELETE,
    FavoritesEffect.OFFER_MOVE to FavoritesFab.MOVE,
  )

/** The cloud categories the sheet lists after every cloud favourite, and the move dialog lists. */
private val CLOUD_CATEGORIES = 0..9

/**
 * How a list in [category] shows a query with [keyword]. Rust decides
 * (`eh_domain::screen::favorites`); a blank keyword counts as none.
 */
internal fun planFavoritesHeading(
  category: Int,
  keyword: String?,
  call: FavoritesCall = nativeFavorites,
): FavoritesHeading {
  val request =
    FavoritesRequest(
      action = FavoritesAction.QUERY_SHOWN,
      category = category,
      keyed = !keyword.isNullOrBlank(),
    )
  val effects = planFavorites(request, call)
  val name = effects.mapNotNull(NAMES::get).singleOrNull()
  return FavoritesHeading(
    name = checkNotNull(name) { "Expected one favourites name" },
    withKeyword = FavoritesEffect.TITLE_NAME_KEYWORD in effects,
    showSearchBar = FavoritesEffect.SHOW_SEARCH_BAR in effects,
    searchLocally = FavoritesEffect.SEARCH_LOCALLY in effects,
    keepPlaceOnRefresh = FavoritesEffect.KEEP_PLACE_ON_REFRESH in effects,
  )
}

/** The categories the sheet's rows pick, in order, for a user [signedIn] or not. Rust decides. */
internal fun planFavoritesSheet(signedIn: Boolean, call: FavoritesCall = nativeFavorites) =
  planFavorites(FavoritesRequest(action = FavoritesAction.SHEET_SHOWN, signedIn = signedIn), call)
    .flatMap { effect ->
      when (effect) {
        FavoritesEffect.LIST_LOCAL -> listOf(FAV_CAT_LOCAL)
        FavoritesEffect.LIST_CLOUD -> listOf(FAV_CAT_ALL)
        FavoritesEffect.LIST_CATEGORIES -> CLOUD_CATEGORIES.toList()
        else -> error("Unexpected favourites sheet row $effect")
      }
    }

/** The action buttons of a list in [category], in the order they show. Rust picks them. */
internal fun planFavoritesFabs(category: Int, call: FavoritesCall = nativeFavorites) =
  planFavorites(FavoritesRequest(action = FavoritesAction.FAB_SHOWN, category = category), call)
    .map { checkNotNull(FABS[it]) { "Unexpected favourites button $it" } }

/**
 * How the favourites page: the local ones from the device, a cloud category by the site's links.
 */
internal enum class FavoritesPaging {
  LOCAL,
  CLOUD,
}

/** How the favourites [paging], and whether a gallery an earlier page listed is dropped. */
internal class FavoritesPager(val paging: FavoritesPaging, val dropRepeated: Boolean)

/** How a list in [category] pages. Rust decides (`eh_domain::screen::favorites`). */
internal fun planFavoritesPager(
  category: Int,
  call: FavoritesCall = nativeFavorites,
): FavoritesPager {
  val request = FavoritesRequest(action = FavoritesAction.PAGER_SHOWN, category = category)
  val effects = planFavorites(request, call)
  val local = FavoritesEffect.PAGE_LOCAL in effects
  require(local != (FavoritesEffect.PAGE_CLOUD in effects)) { "Expected one kind of paging" }
  return FavoritesPager(
    paging = if (local) FavoritesPaging.LOCAL else FavoritesPaging.CLOUD,
    dropRepeated = FavoritesEffect.DROP_REPEATED_GALLERIES in effects,
  )
}

/** Which local favourites load. */
internal enum class LocalFavorites {
  ALL,
  MATCHES,
}

/** Which local favourites load for a query with [keyword]. Rust decides; a blank one is none. */
internal fun planLocalFavorites(keyword: String?, call: FavoritesCall = nativeFavorites) =
  planFavorites(
      FavoritesRequest(
        action = FavoritesAction.LOCAL_SOURCE_CREATED,
        keyed = !keyword.isNullOrBlank(),
      ),
      call,
    )
    .map {
      when (it) {
        FavoritesEffect.LOAD_ALL_LOCAL -> LocalFavorites.ALL
        FavoritesEffect.LOAD_LOCAL_MATCHES -> LocalFavorites.MATCHES
        else -> error("Unexpected local favourites $it")
      }
    }
    .single()

/**
 * What a loaded cloud page does besides showing, as Rust plans it; [rememberCategories] keeps them.
 */
internal fun cloudPageLoaded(
  rememberCategories: () -> Unit,
  call: FavoritesCall = nativeFavorites,
) {
  for (effect in
    planFavorites(FavoritesRequest(action = FavoritesAction.CLOUD_PAGE_LOADED), call)) {
    when (effect) {
      FavoritesEffect.REMEMBER_CATEGORIES -> rememberCategories()
      else -> error("$effect is not a step")
    }
  }
}

/** The action buttons while galleries are selected, in the order they show. Rust picks them. */
internal fun planFavoritesSelectionFabs(call: FavoritesCall = nativeFavorites) =
  planFavorites(FavoritesRequest(action = FavoritesAction.SELECTION_FAB_SHOWN), call).map {
    checkNotNull(FABS[it]) { "Unexpected favourites button $it" }
  }

/**
 * What the favourites' query and batch actions need Android for. Each method runs one effect Rust
 * returned; none decides anything.
 */
internal interface FavoritesSteps {
  /** Loads [category] in place of the list's query. */
  fun loadCategory(category: Int)

  /** Reloads the list. */
  fun refreshList()

  /** Remembers [category] as the one to open next time. */
  fun rememberCategory(category: Int)

  /** Shows the action button again. */
  fun showFab()

  /** Hides the action button. */
  fun hideFab()

  /** Clears the selection. */
  fun clearSelection()

  /** Loads the list's category with [keyword]. */
  fun searchCategory(keyword: String)

  /** Opens a random local favourite, when there is one. */
  suspend fun openRandomLocal()

  /** Asks for a date; returns it as `yyyy-MM-dd`. */
  suspend fun pickDate(): String

  /** Makes the list load from [date]. */
  fun seekDate(date: String)

  /** Makes the list load from the start. */
  fun resetPosition()

  /** Makes the list load its oldest favourites. */
  fun jumpToOldest()

  /** Takes the selected galleries, leaving none selected. */
  fun takeSelection(): List<BaseGalleryInfo>

  /** Downloads [galleries]; a failure shows. */
  suspend fun download(galleries: List<BaseGalleryInfo>)

  /** Asks to delete [count] favourites; returns once confirmed. */
  suspend fun confirmDelete(count: Int)

  /** The category the list shows. */
  fun shownCategory(): Int

  /** Asks which of [categories] to move to; returns the picked row. */
  suspend fun pickDestination(categories: List<Int>): Int

  /**
   * Runs [plan] on [galleries] from [source], to [destination] when it moves them; a failure shows.
   */
  suspend fun runBatch(
    plan: FavoriteBatchPlan,
    galleries: List<BaseGalleryInfo>,
    source: Int,
    destination: Int?,
  )
}

/**
 * Runs the favourites' query and batch steps, which Rust orders (`eh_domain::screen::favorites`):
 * each action is planned, its effects run in order on [steps], and an effect that reports what
 * happened has that report planned next. Taps without a coroutine start in [scope], the screen's,
 * and run at once until they first wait, as the original's handlers did; the action buttons' taps
 * already run in one. A batch is planned by [batch] (`eh_domain::favorite_batch`) and a picked row
 * becomes a category by [destinationAt].
 */
internal class FavoritesController(
  private val steps: FavoritesSteps,
  private val scope: CoroutineScope,
  private val call: FavoritesCall = nativeFavorites,
  private val batch: (source: Int, destination: Int?) -> FavoriteBatchPlan =
    { source, destination ->
      planFavoriteBatch(source, destination)
    },
  private val destinationAt: (index: Int, rows: Int) -> Int = ::selectedBulkFavoriteDestination,
) {
  /** What an action's effects act on. */
  private class Target(
    val category: Int = 0,
    val keyword: String = "",
    val closeSheet: () -> Unit = {},
  ) {
    var date: String? = null
    var galleries: List<BaseGalleryInfo> = emptyList()
    val destinations = mutableListOf<Int>()
    var destination: Int? = null
    var source = 0
    var plan: FavoriteBatchPlan? = null
  }

  /** [category] was picked in the side sheet, which [closeSheet] closes. */
  fun categoryPicked(category: Int, closeSheet: () -> Unit) =
    start(
      FavoritesRequest(action = FavoritesAction.CATEGORY_PICKED),
      Target(category = category, closeSheet = closeSheet),
    )

  /** The search [keyword] was applied. */
  fun searchApplied(keyword: String) =
    start(FavoritesRequest(action = FavoritesAction.SEARCH_APPLIED), Target(keyword = keyword))

  /** The search bar opened, or closed. */
  fun searchBarToggled(expanded: Boolean) =
    start(FavoritesRequest(action = FavoritesAction.SEARCH_BAR_TOGGLED, expanded = expanded))

  /** The shuffle button. */
  suspend fun shuffleTapped() = run(FavoritesRequest(action = FavoritesAction.SHUFFLE_TAPPED))

  /** The go-to button. */
  suspend fun goToTapped() = run(FavoritesRequest(action = FavoritesAction.GO_TO_TAPPED))

  /** The refresh button. */
  suspend fun refreshTapped() = run(FavoritesRequest(action = FavoritesAction.REFRESH_TAPPED))

  /** The list was pulled down at its start. */
  fun listPulled() = start(FavoritesRequest(action = FavoritesAction.LIST_PULLED))

  /** The last-page button. */
  suspend fun lastPageTapped() = run(FavoritesRequest(action = FavoritesAction.LAST_PAGE_TAPPED))

  /** The download button. */
  suspend fun downloadTapped() = run(FavoritesRequest(action = FavoritesAction.DOWNLOAD_TAPPED))

  /** The delete button. */
  suspend fun deleteTapped() = run(FavoritesRequest(action = FavoritesAction.DELETE_TAPPED))

  /** The move button, for a user [signedIn] or not. */
  suspend fun moveTapped(signedIn: Boolean) =
    run(FavoritesRequest(action = FavoritesAction.MOVE_TAPPED, signedIn = signedIn))

  private fun start(request: FavoritesRequest, target: Target = Target()) {
    scope.launch(start = CoroutineStart.UNDISPATCHED) { run(request, target) }
  }

  /** Plans [first] and runs its effects in order; a report is planned next. */
  private suspend fun run(first: FavoritesRequest, target: Target = Target()) {
    var request: FavoritesRequest? = first
    while (request != null) {
      val current = request
      request = null
      for (effect in planFavorites(current, call)) {
        request = step(effect, target)
        if (request != null) break
      }
    }
  }

  private suspend fun step(effect: FavoritesEffect, target: Target): FavoritesRequest? {
    when (effect) {
      FavoritesEffect.LOAD_CATEGORY -> steps.loadCategory(target.category)
      FavoritesEffect.REFRESH_LIST -> steps.refreshList()
      FavoritesEffect.REMEMBER_CATEGORY -> steps.rememberCategory(target.category)
      FavoritesEffect.SHOW_FAB -> steps.showFab()
      FavoritesEffect.HIDE_FAB -> steps.hideFab()
      FavoritesEffect.CLOSE_SHEET -> target.closeSheet()
      FavoritesEffect.SEARCH_CATEGORY -> steps.searchCategory(target.keyword)
      FavoritesEffect.CLEAR_SELECTION -> steps.clearSelection()
      FavoritesEffect.OPEN_RANDOM_LOCAL -> steps.openRandomLocal()
      FavoritesEffect.PICK_DATE -> {
        target.date = steps.pickDate()
        return FavoritesRequest(action = FavoritesAction.DATE_CHOSEN)
      }
      FavoritesEffect.SEEK_DATE -> steps.seekDate(checkNotNull(target.date))
      FavoritesEffect.RESET_POSITION -> steps.resetPosition()
      FavoritesEffect.JUMP_TO_OLDEST -> steps.jumpToOldest()
      FavoritesEffect.TAKE_SELECTION -> target.galleries = steps.takeSelection()
      FavoritesEffect.DOWNLOAD_SELECTION -> steps.download(target.galleries)
      FavoritesEffect.CONFIRM_DELETE -> {
        steps.confirmDelete(target.galleries.size)
        return FavoritesRequest(action = FavoritesAction.DELETE_CONFIRMED)
      }
      FavoritesEffect.PLAN_DELETE -> return planned(FavoritesAction.DELETE_PLANNED, target)
      FavoritesEffect.LIST_LOCAL -> target.destinations += FAV_CAT_LOCAL
      FavoritesEffect.LIST_CATEGORIES -> target.destinations += CLOUD_CATEGORIES
      FavoritesEffect.PICK_DESTINATION -> {
        val index = steps.pickDestination(target.destinations.toList())
        target.destination = destinationAt(index, target.destinations.size)
        return FavoritesRequest(action = FavoritesAction.DESTINATION_PICKED)
      }
      FavoritesEffect.PLAN_MOVE -> return planned(FavoritesAction.MOVE_PLANNED, target)
      FavoritesEffect.RUN_BATCH ->
        steps.runBatch(
          checkNotNull(target.plan),
          target.galleries,
          target.source,
          target.destination,
        )
      else -> error("$effect is not a step")
    }
    return null
  }

  /** Plans the batch from the list's category to the picked one, if any; reports it as [action]. */
  private fun planned(action: FavoritesAction, target: Target): FavoritesRequest {
    target.source = steps.shownCategory()
    val plan = batch(target.source, target.destination)
    target.plan = plan
    return FavoritesRequest(action = action, refresh = plan.refresh)
  }
}
