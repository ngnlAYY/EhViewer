package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_ALL
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.RegisterHostActivity
import io.ktor.client.request.HttpRequestData
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/favorites"

/** The site's ten favourite categories and how many galleries each holds. */
private val CATEGORIES = listOf("Read later", "Series") + (2..9).map { "Shelf $it" }
private val COUNTS = intArrayOf(4, 0, 12, 3, 0, 0, 7, 0, 1, 2)

/** A favourites page: the category panel the site shows above the sample list page. */
private fun favoritesPage(): String {
  val panel = buildString {
    CATEGORIES.forEachIndexed { index, name ->
      append("<div class=\"fp\"><i></i><b>${COUNTS[index]}</b><i></i><i></i><i></i>")
      append("<span>$name</span></div>")
    }
    // The site's last row is not a category.
    append("<div class=\"fp\">Favorites</div>")
  }
  return FakeSite.page("gallery_list.html").replace("<body>", "<body>$panel")
}

/** The local favourites the tests store; the newest shows first. */
private val LOCAL =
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
 * Screenshot and interaction gate for [FavouritesScreen]'s query (ADR 0009: render-only refactors
 * keep pixels and interactions): titles, the category sheet, the search and the action buttons,
 * rendered by [ListScreenHost].
 *
 * The baselines were recorded before these steps move to Rust. Local favourites live in the host
 * build's `eh.db`; cloud favourites load from [FakeSite]'s favourites page, and each test checks
 * the address a step loads. The favourites, the search history and the settings the screen reads
 * and writes are put back after each test.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class FavoritesQueryScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  private val site = FakeSite { request ->
    favoritesPage().takeIf { request.isFavorites() }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(site)
      .around(composeRule)

  private val host = ListScreenHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  private var signedIn = false
  private var recentCategory = FAV_CAT_LOCAL
  private var categories = emptyArray<String>()
  private var counts = IntArray(0)
  private var cloudCount = 0

  @Before
  fun prepare() {
    signedIn = Settings.hasSignedIn.value
    recentCategory = Settings.recentFavCat
    categories = Settings.favCat
    counts = Settings.favCount
    cloudCount = Settings.favCloudCount
    Settings.favCat = CATEGORIES.toTypedArray()
    Settings.favCount = COUNTS
    Settings.favCloudCount = COUNTS.sum()
    runBlocking {
      SearchHistory.clear()
      // Stored oldest first; the list shows the newest first.
      LOCAL.reversed().forEach { EhDB.putLocalFavorites(it) }
    }
  }

  @After
  fun restore() {
    runBlocking {
      EhDB.removeLocalFavorites(LOCAL)
      SearchHistory.clear()
    }
    Settings.hasSignedIn.value = signedIn
    Settings.recentFavCat = recentCategory
    Settings.favCat = categories
    Settings.favCount = counts
    Settings.favCloudCount = cloudCount
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocal() {
    showLocal()
    host.capture("compact_local")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocalEmpty() {
    runBlocking { EhDB.removeLocalFavorites(LOCAL) }
    showLocal(until = host.string(R.string.gallery_list_empty_hit))
    host.capture("compact_local_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCloud() {
    showCloud(FAV_CAT_ALL)
    host.capture("compact_cloud")
    assertEquals("all", favorites().single().url.parameters["favcat"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCategory() {
    showCloud(2)
    host.capture("compact_category")
    assertEquals("2", favorites().single().url.parameters["favcat"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theCloudListRemembersTheCategoriesItLoads() {
    Settings.favCat = Array(10) { "Old $it" }
    Settings.favCount = IntArray(10)
    Settings.favCloudCount = 0
    showCloud(FAV_CAT_ALL)
    assertContentEquals(CATEGORIES.toTypedArray(), Settings.favCat)
    assertContentEquals(COUNTS, Settings.favCount)
    assertEquals(COUNTS.sum(), Settings.favCloudCount)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSheet() {
    showCloud(FAV_CAT_ALL)
    host.openSheetNextToAvatar()
    host.capture("compact_sheet")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSheet() {
    showCloud(FAV_CAT_ALL)
    host.openSheetNextToAvatar()
    host.capture("expanded_sheet")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSheetSignedOut() {
    showLocal()
    host.openSheetNextToAvatar()
    host.capture("compact_sheet_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun pickingACategoryLoadsItAndRemembersIt() {
    showCloud(FAV_CAT_ALL)
    host.openSheetNextToAvatar()
    site.requests.clear()
    composeRule.onNode(hasText(CATEGORIES[2]) and hasClickAction()).performClick()
    host.awaitUntil { favorites().isNotEmpty() }
    composeRule.mainClock.advanceTimeBy(SHEET_MILLIS)
    host.awaitIdle()
    assertEquals("2", favorites().single().url.parameters["favcat"], site.requests.toString())
    assertEquals(2, Settings.recentFavCat)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun pickingLocalFavoritesShowsThem() {
    showCloud(FAV_CAT_ALL)
    host.openSheetNextToAvatar()
    site.requests.clear()
    composeRule
      .onNode(hasText(host.string(R.string.local_favorites)) and hasClickAction())
      .performClick()
    host.awaitText(LOCAL.first().title!!)
    assertEquals(emptyList(), favorites())
    assertEquals(FAV_CAT_LOCAL, Settings.recentFavCat)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearched() {
    showCloud(FAV_CAT_ALL)
    site.requests.clear()
    search("sample")
    host.awaitUntil { favorites().isNotEmpty() }
    host.awaitText(FIRST_GALLERY)
    host.capture("compact_searched")
    val url = favorites().single().url
    assertEquals("all", url.parameters["favcat"], site.requests.toString())
    assertEquals("sample", url.parameters["f_search"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchKeepsTheCategory() {
    showCloud(2)
    site.requests.clear()
    search("sample")
    host.awaitUntil { favorites().isNotEmpty() }
    val url = favorites().single().url
    assertEquals("2", url.parameters["favcat"], site.requests.toString())
    assertEquals("sample", url.parameters["f_search"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aLocalSearchFindsTheLocalFavorites() {
    showLocal()
    search("Second")
    host.awaitUntil {
      composeRule.onAllNodesWithText(LOCAL.first().title!!).fetchSemanticsNodes().isEmpty()
    }
    host.awaitText(LOCAL.last().title!!)
    assertEquals(emptyList(), favorites())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocalFab() {
    showLocal()
    host.expandFab()
    host.capture("compact_local_fab")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCloudFab() {
    showCloud(FAV_CAT_ALL)
    host.expandFab()
    host.capture("compact_cloud_fab")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun shuffleOpensALocalFavorite() {
    showLocal()
    host.expandFab()
    host.tapFab(0)
    host.awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun refreshLoadsTheCategoryFromTheStart() {
    showCloud(2)
    host.expandFab()
    site.requests.clear()
    host.tapFab(1)
    host.awaitUntil { favorites().isNotEmpty() }
    assertEquals(
      "https://e-hentai.org/favorites.php?favcat=2",
      favorites().single().url.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun lastPageLoadsTheOldestFavorites() {
    showCloud(2)
    host.expandFab()
    site.requests.clear()
    host.tapFab(2)
    host.awaitUntil { favorites().isNotEmpty() }
    assertEquals(
      "https://e-hentai.org/favorites.php?favcat=2&prev=1-0",
      favorites().first().url.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aChosenDateSeeksTheList() {
    showCloud(2)
    host.expandFab()
    host.tapFab(0)
    composeRule.onNodeWithContentDescription("Switch to text input mode").performClick()
    host.awaitIdle()
    site.requests.clear()
    host.dialogField().performTextInput("01022020")
    host.confirm()
    host.awaitUntil { favorites().isNotEmpty() }
    assertEquals(
      "https://e-hentai.org/favorites.php?favcat=2&next=2&seek=2020-01-02",
      favorites().first().url.toString(),
    )
  }

  private fun showLocal(until: String = LOCAL.first().title!!) {
    Settings.hasSignedIn.value = false
    Settings.recentFavCat = FAV_CAT_LOCAL
    host.show(until) { FavouritesScreen(navigator) }
  }

  private fun showCloud(category: Int) {
    Settings.hasSignedIn.value = true
    Settings.recentFavCat = category
    host.show { FavouritesScreen(navigator) }
  }

  /** Opens the search bar, types [text] and applies it as the keyboard's search key does. */
  private fun search(text: String) {
    val field = composeRule.onNode(hasSetTextAction())
    field.performClick()
    host.awaitIdle()
    field.performTextReplacement(text)
    field.performImeAction()
    host.awaitIdle()
  }

  private fun HttpRequestData.isFavorites() =
    url.host == "e-hentai.org" && url.encodedPath == "/favorites.php"

  private fun favorites() = site.requests.filter { it.isFavorites() }
}
