package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.gallery.FavoriteBatchAction
import com.hippo.ehviewer.bridge.gallery.FavoriteBatchPlan
import com.hippo.ehviewer.bridge.screen.FavoritesScreenWire
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_ALL
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

/** [FavoritesController] and the plans against Rust's recorded answers. */
class FavoritesControllerTest {
  private val steps = mutableListOf<String>()

  private val selected = listOf(BaseGalleryInfo(gid = 2001), BaseGalleryInfo(gid = 2002))

  /** The category the list shows. */
  private var shown = 2

  /** The row the move dialog picks; null dismisses it. */
  private var picked: Int? = 0

  /** Whether the delete dialog is confirmed. */
  private var confirms = true

  /** The batch the next plan returns. */
  private var nextPlan = FavoriteBatchPlan(FavoriteBatchAction.DELETE_CLOUD, refresh = true)

  private val recorder =
    object : FavoritesSteps {
      override fun loadCategory(category: Int) {
        steps += "load $category"
      }

      override fun refreshList() {
        steps += "refresh"
      }

      override fun rememberCategory(category: Int) {
        steps += "remember $category"
      }

      override fun showFab() {
        steps += "show fab"
      }

      override fun hideFab() {
        steps += "hide fab"
      }

      override fun clearSelection() {
        steps += "clear selection"
      }

      override fun searchCategory(keyword: String) {
        steps += "search $keyword"
      }

      override suspend fun openRandomLocal() {
        steps += "open random"
      }

      override suspend fun pickDate(): String {
        steps += "pick date"
        return "2020-01-02"
      }

      override fun seekDate(date: String) {
        steps += "seek $date"
      }

      override fun resetPosition() {
        steps += "reset"
      }

      override fun jumpToOldest() {
        steps += "oldest"
      }

      override fun takeSelection(): List<BaseGalleryInfo> {
        steps += "take"
        return selected
      }

      override suspend fun download(galleries: List<BaseGalleryInfo>) {
        steps += "download ${galleries.map { it.gid }}"
      }

      override suspend fun confirmDelete(count: Int) {
        steps += "confirm $count"
        if (!confirms) throw CancellationException("Dismissed")
      }

      override fun shownCategory(): Int {
        steps += "category"
        return shown
      }

      override suspend fun pickDestination(categories: List<Int>): Int {
        steps += "pick $categories"
        return picked ?: throw CancellationException("Dismissed")
      }

      override suspend fun runBatch(
        plan: FavoriteBatchPlan,
        galleries: List<BaseGalleryInfo>,
        source: Int,
        destination: Int?,
      ) {
        steps += "run ${plan.action} ${galleries.map { it.gid }} $source $destination"
      }
    }

  private val call = FavoritesScreenWire::nativeCall

  private fun controller(scope: CoroutineScope) =
    FavoritesController(
      recorder,
      scope,
      call,
      batch = { source, destination ->
        steps += "plan $source $destination"
        nextPlan
      },
      destinationAt = { index, rows ->
        steps += "row $index of $rows"
        if (index == 0) FAV_CAT_LOCAL else index - 1
      },
    )

  @Test
  fun eachCategoryHasItsHeading() {
    val local = planFavoritesHeading(FAV_CAT_LOCAL, null, call)
    assertEquals(FavoritesName.LOCAL, local.name)
    assertEquals(
      listOf(false, true, true, true),
      listOf(local.withKeyword, local.showSearchBar, local.searchLocally, local.keepPlaceOnRefresh),
    )
    assertEquals(true, planFavoritesHeading(FAV_CAT_LOCAL, "sample", call).withKeyword)
    val cloud = planFavoritesHeading(FAV_CAT_ALL, " ", call)
    assertEquals(FavoritesName.CLOUD, cloud.name)
    assertEquals(
      listOf(false, false, false, false),
      listOf(cloud.withKeyword, cloud.showSearchBar, cloud.searchLocally, cloud.keepPlaceOnRefresh),
    )
    assertEquals(FavoritesName.CATEGORY, planFavoritesHeading(2, null, call).name)
    assertEquals(true, planFavoritesHeading(2, "sample", call).withKeyword)
  }

  @Test
  fun theSheetListsTheCloudOnlyWhenSignedIn() {
    assertEquals(listOf(FAV_CAT_LOCAL), planFavoritesSheet(signedIn = false, call))
    assertEquals(
      listOf(FAV_CAT_LOCAL, FAV_CAT_ALL) + (0..9),
      planFavoritesSheet(signedIn = true, call),
    )
  }

  @Test
  fun onlyTheLocalFavoritesShuffle() {
    assertEquals(
      listOf(
        FavoritesFab.SHUFFLE,
        FavoritesFab.GO_TO,
        FavoritesFab.REFRESH,
        FavoritesFab.LAST_PAGE,
      ),
      planFavoritesFabs(FAV_CAT_LOCAL, call),
    )
    assertEquals(
      listOf(FavoritesFab.GO_TO, FavoritesFab.REFRESH, FavoritesFab.LAST_PAGE),
      planFavoritesFabs(2, call),
    )
  }

  @Test
  fun aPickedCategoryLoadsIsRememberedAndTheSheetCloses() =
    runBlocking(Dispatchers.Unconfined) {
      controller(this).categoryPicked(2) { steps += "close sheet" }
      assertEquals(listOf("load 2", "refresh", "remember 2", "show fab", "close sheet"), steps)
    }

  @Test
  fun aSearchLoadsTheCategoryWithItsKeyword() =
    runBlocking(Dispatchers.Unconfined) {
      controller(this).searchApplied("sample")
      assertEquals(listOf("search sample", "refresh"), steps)
    }

  @Test
  fun theSearchBarHidesTheButtonAndClearsTheSelection() =
    runBlocking(Dispatchers.Unconfined) {
      val favorites = controller(this)
      favorites.searchBarToggled(true)
      favorites.searchBarToggled(false)
      assertEquals(listOf("hide fab", "clear selection", "show fab"), steps)
    }

  @Test
  fun theActionButtonsMoveTheList() =
    runBlocking(Dispatchers.Unconfined) {
      val favorites = controller(this)
      favorites.shuffleTapped()
      favorites.goToTapped()
      favorites.refreshTapped()
      favorites.listPulled()
      favorites.lastPageTapped()
      assertEquals(
        listOf(
          "open random",
          "pick date",
          "seek 2020-01-02",
          "refresh",
          "reset",
          "refresh",
          "reset",
          "refresh",
          "oldest",
          "refresh",
        ),
        steps,
      )
    }

  @Test
  fun aSelectionOffersSelectAllDownloadDeleteAndMove() {
    assertEquals(
      listOf(
        FavoritesFab.SELECT_ALL,
        FavoritesFab.DOWNLOAD,
        FavoritesFab.DELETE,
        FavoritesFab.MOVE,
      ),
      planFavoritesSelectionFabs(call),
    )
  }

  @Test
  fun downloadTakesTheSelection() =
    runBlocking(Dispatchers.Unconfined) {
      controller(this).downloadTapped()
      assertEquals(listOf("take", "download [2001, 2002]"), steps)
    }

  @Test
  fun aDeleteTakesTheSelectionBeforeItAsksThenRunsAndReloads() =
    runBlocking(Dispatchers.Unconfined) {
      controller(this).deleteTapped()
      assertEquals(
        listOf(
          "take",
          "confirm 2",
          "category",
          "plan 2 null",
          "run DELETE_CLOUD [2001, 2002] 2 null",
          "refresh",
        ),
        steps,
      )
    }

  @Test
  fun aDeleteReloadsOnlyWhenItsPlanSays() =
    runBlocking(Dispatchers.Unconfined) {
      nextPlan = FavoriteBatchPlan(FavoriteBatchAction.NONE, refresh = false)
      controller(this).deleteTapped()
      assertEquals(
        listOf("take", "confirm 2", "category", "plan 2 null", "run NONE [2001, 2002] 2 null"),
        steps,
      )
    }

  @Test
  fun aCancelledDeleteHasAlreadyTakenTheSelection() =
    runBlocking(Dispatchers.Unconfined) {
      confirms = false
      assertFailsWith<CancellationException> { controller(this).deleteTapped() }
      assertEquals(listOf("take", "confirm 2"), steps)
    }

  @Test
  fun aMoveSignedOutOffersOnlyTheLocalFavorites() =
    runBlocking(Dispatchers.Unconfined) {
      nextPlan = FavoriteBatchPlan(FavoriteBatchAction.SAVE_LOCAL, refresh = true)
      controller(this).moveTapped(signedIn = false)
      assertEquals(
        listOf(
          "pick [-2]",
          "row 0 of 1",
          "take",
          "category",
          "plan 2 -2",
          "run SAVE_LOCAL [2001, 2002] 2 -2",
          "refresh",
        ),
        steps,
      )
    }

  @Test
  fun aMoveSignedInOffersTheCategoriesToo() =
    runBlocking(Dispatchers.Unconfined) {
      shown = FAV_CAT_LOCAL
      picked = 3
      nextPlan = FavoriteBatchPlan(FavoriteBatchAction.UPLOAD_THEN_REMOVE_LOCAL, refresh = true)
      controller(this).moveTapped(signedIn = true)
      assertEquals(
        listOf(
          "pick ${listOf(FAV_CAT_LOCAL) + (0..9)}",
          "row 3 of 11",
          "take",
          "category",
          "plan -2 2",
          "run UPLOAD_THEN_REMOVE_LOCAL [2001, 2002] -2 2",
          "refresh",
        ),
        steps,
      )
    }

  @Test
  fun aMoveThatChangesNothingRunsNothing() =
    runBlocking(Dispatchers.Unconfined) {
      picked = 3
      nextPlan = FavoriteBatchPlan(FavoriteBatchAction.NONE, refresh = false)
      controller(this).moveTapped(signedIn = true)
      assertEquals(
        listOf(
          "pick ${listOf(FAV_CAT_LOCAL) + (0..9)}",
          "row 3 of 11",
          "take",
          "category",
          "plan 2 2",
        ),
        steps,
      )
    }

  @Test
  fun aDismissedMoveKeepsTheSelection() =
    runBlocking(Dispatchers.Unconfined) {
      picked = null
      assertFailsWith<CancellationException> { controller(this).moveTapped(signedIn = false) }
      assertEquals(listOf("pick [-2]"), steps)
    }

  @Test
  fun theLocalFavoritesPageFromTheDeviceAndACategoryByItsLinks() {
    val local = planFavoritesPager(FAV_CAT_LOCAL, call)
    assertEquals(FavoritesPaging.LOCAL to false, local.paging to local.dropRepeated)
    for (category in listOf(FAV_CAT_ALL, 2)) {
      val cloud = planFavoritesPager(category, call)
      assertEquals(FavoritesPaging.CLOUD to true, cloud.paging to cloud.dropRepeated)
    }
    assertEquals(LocalFavorites.ALL, planLocalFavorites(null, call))
    assertEquals(LocalFavorites.ALL, planLocalFavorites(" ", call))
    assertEquals(LocalFavorites.MATCHES, planLocalFavorites("sample", call))
  }

  @Test
  fun aLoadedCloudPageRemembersTheCategories() {
    cloudPageLoaded(rememberCategories = { steps += "remember categories" }, call)
    assertEquals(listOf("remember categories"), steps)
  }

  @Test
  fun anOutOfRangeCategoryIsRefused() {
    assertFailsWith<RustFailureException> {
      planFavoritesFabs(10, call)
    }
  }
}
