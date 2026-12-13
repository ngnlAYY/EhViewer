package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.screen.FavoritesScreenWire
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_ALL
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

/** [FavoritesController] and the plans against Rust's recorded answers. */
class FavoritesControllerTest {
  private val steps = mutableListOf<String>()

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
    }

  private val call = FavoritesScreenWire::nativeCall

  private fun controller(scope: CoroutineScope) = FavoritesController(recorder, scope, call)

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
  fun anOutOfRangeCategoryIsRefused() {
    assertFailsWith<RustFailureException> {
      planFavoritesFabs(10, call)
    }
  }
}
