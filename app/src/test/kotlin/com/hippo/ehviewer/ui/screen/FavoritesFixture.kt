package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import com.hippo.ehviewer.ui.FakeSite
import kotlinx.coroutines.runBlocking
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/** The site's ten favourite categories and how many galleries each holds. */
internal val FAVORITE_CATEGORIES = listOf("Read later", "Series") + (2..9).map { "Shelf $it" }
internal val FAVORITE_COUNTS = intArrayOf(4, 0, 12, 3, 0, 0, 7, 0, 1, 2)

/** The galleries on the sample list page, which the cloud favourites show. */
internal val CLOUD_GIDS = (1L..4L).map { 3_000_000L + it }

/** A favourites page: the category panel the site shows above the sample list page. */
internal fun favoritesPage(): String {
  val panel = buildString {
    FAVORITE_CATEGORIES.forEachIndexed { index, name ->
      append("<div class=\"fp\"><i></i><b>${FAVORITE_COUNTS[index]}</b><i></i><i></i><i></i>")
      append("<span>$name</span></div>")
    }
    // The site's last row is not a category.
    append("<div class=\"fp\">Favorites</div>")
  }
  return FakeSite.page("gallery_list.html").replace("<body>", "<body>$panel")
}

/** The local favourites the tests store; the newest shows first. */
internal val LOCAL_FAVORITES =
  listOf(
    BaseGalleryInfo(
      gid = 2001,
      token = "dddddddddd",
      thumbKey = "dd/dd/dddddddddd-2001-250-350-jpg_250.jpg",
      title = "First local favourite",
      category = EhUtils.DOUJINSHI,
      posted = "2026-10-01 09:00",
      uploader = "uploader one",
      rating = 4.0f,
      pages = 30,
      simpleLanguage = "EN",
    ),
    BaseGalleryInfo(
      gid = 2002,
      token = "eeeeeeeeee",
      thumbKey = "ee/ee/eeeeeeeeee-2002-250-350-jpg_250.jpg",
      title = "Second local favourite",
      category = EhUtils.MANGA,
      posted = "2026-10-02 10:30",
      uploader = "uploader two",
      rating = 3.5f,
      pages = 120,
    ),
  )

/**
 * Keeps the favourites as they were around one test. It stores [LOCAL_FAVORITES] in the host
 * build's database and makes the site's categories the ones the app last loaded; afterwards it
 * removes every local favourite a test can store (the cloud galleries too), clears the search
 * history the search bar recorded and puts the favourites' settings back.
 */
internal class KeepFavorites : TestWatcher() {
  private var signedIn = false
  private var recentCategory = FAV_CAT_LOCAL
  private var categories = emptyArray<String>()
  private var counts = IntArray(0)
  private var cloudCount = 0

  override fun starting(description: Description) {
    signedIn = Settings.hasSignedIn.value
    recentCategory = Settings.recentFavCat
    categories = Settings.favCat
    counts = Settings.favCount
    cloudCount = Settings.favCloudCount
    Settings.favCat = FAVORITE_CATEGORIES.toTypedArray()
    Settings.favCount = FAVORITE_COUNTS
    Settings.favCloudCount = FAVORITE_COUNTS.sum()
    runBlocking {
      SearchHistory.clear()
      // Stored oldest first; the list shows the newest first.
      LOCAL_FAVORITES.reversed().forEach { EhDB.putLocalFavorites(it) }
    }
  }

  override fun finished(description: Description) {
    runBlocking {
      EhDB.removeLocalFavorites(LOCAL_FAVORITES + CLOUD_GIDS.map { BaseGalleryInfo(gid = it) })
      SearchHistory.clear()
    }
    Settings.hasSignedIn.value = signedIn
    Settings.recentFavCat = recentCategory
    Settings.favCat = categories
    Settings.favCount = counts
    Settings.favCloudCount = cloudCount
  }
}
