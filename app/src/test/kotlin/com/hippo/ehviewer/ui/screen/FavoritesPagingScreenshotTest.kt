package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.RegisterHostActivity
import io.ktor.client.request.HttpRequestData
import io.ktor.http.Url
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/favorites"

/** The cloud category the tests page through. */
private const val CATEGORY = 2

/** The category's pages run from 0, the newest favourites, to this one, the oldest. */
private const val OLDEST = 3

/** Galleries on each sample page. */
private const val PER_PAGE = 4

/** The title the oldest page gives its last gallery, which is the newest page's first again. */
private const val REPEATED = "Repeated gallery"

/** The [item]th gallery id (1 to 4) on page [page]; pages after the first shift the ids. */
private fun gid(page: Int, item: Int) =
  if (page == 0) "300000$item" else "3%03d0%d".format(page, item)

/**
 * Favourites page [page]: the sample page's galleries under the category panel, with the site's
 * links to the pages before and after it. The oldest page ends with the newest page's first
 * gallery, as the site lists a gallery twice when the favourites move while they are paged.
 */
private fun cloudPage(page: Int): String {
  var shifted =
    favoritesPage().replace(Regex("300000(\\d)")) { gid(page, it.groupValues[1].toInt()) }
  if (page == OLDEST) {
    shifted =
      shifted.replace(gid(OLDEST, PER_PAGE), gid(0, 1)).replace("Sample gallery four", REPEATED)
  }
  val base = "https://e-hentai.org/favorites.php?favcat=$CATEGORY"
  val links = buildString {
    if (page > 0) append("<a id=\"uprev\" href=\"$base&amp;prev=${gid(page, 1)}\">&lt;</a>")
    if (page < OLDEST) {
      append("<a id=\"unext\" href=\"$base&amp;next=${gid(page, PER_PAGE)}\">&gt;</a>")
    }
  }
  return shifted.replace("</body>", "$links</body>")
}

/**
 * The page a request asks for: the one after the page ending with `next`, the one before the page
 * starting with `prev`, the oldest for the last page's `prev=1-0`, otherwise the newest.
 */
private fun requestedPage(url: Url): Int? {
  val next = url.parameters["next"]
  val prev = url.parameters["prev"]
  return when {
    next != null -> (0 until OLDEST).firstOrNull { gid(it, PER_PAGE) == next }?.plus(1)
    prev == "1-0" -> OLDEST
    prev != null -> (1..OLDEST).firstOrNull { gid(it, 1) == prev }?.minus(1)
    else -> 0
  }
}

/** Local favourites enough for several of the local list's pages; the newest is the last. */
private val MANY_LOCAL =
  (1..45).map {
    BaseGalleryInfo(
      gid = 5_000L + it,
      token = "ffffffffff",
      thumbKey = "ff/ff/ffffffffff-${5_000 + it}-250-350-jpg_250.jpg",
      title = "Local favourite %02d".format(it),
      category = EhUtils.NON_H,
      posted = "2026-09-01 08:00",
      uploader = "uploader many",
      rating = 3.0f,
      pages = it,
    )
  }

/**
 * Screenshot and interaction gate for [FavouritesScreen]'s paging (ADR 0009: render-only refactors
 * keep pixels and interactions): the cloud pages a category loads after and before the one it
 * shows, a page that fails to load, a gallery two pages list, the local favourites' pages, and
 * pulling the list down.
 *
 * The baselines were recorded before paging moved to Rust. The category's pages link to each other
 * as the site's do; each test checks the addresses the list loads. [KeepFavorites] puts back the
 * favourites and settings; the many local favourites are removed after each test.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class FavoritesPagingScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** A page the site cannot reach, as if the connection dropped. */
  private var unreachable: Int? = null

  private val site = FakeSite { request ->
    if (request.isFavorites()) {
      requestedPage(request.url)?.takeIf { it != unreachable }?.let(::cloudPage)
    } else {
      null
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(KeepFavorites())
      .around(site)
      .around(composeRule)

  private val host = ListScreenHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  @After fun removeManyLocal() = runBlocking { EhDB.removeLocalFavorites(MANY_LOCAL) }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCloudNextPages() {
    showCloud()
    host.awaitUntil { favorites().size == OLDEST + 1 }
    list(FIRST_GALLERY).performScrollToIndex((OLDEST + 1) * PER_PAGE - 2)
    host.awaitIdle()
    host.capture("compact_cloud_next_pages")
    assertEquals(listOf(null, gid(0, PER_PAGE), gid(1, PER_PAGE), gid(2, PER_PAGE)), nexts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aGalleryOnTwoPagesShowsOnce() {
    showCloud()
    host.awaitUntil { favorites().size == OLDEST + 1 }
    list(FIRST_GALLERY).performScrollToIndex((OLDEST + 1) * PER_PAGE - 2)
    host.awaitIdle()
    host.awaitText("Sample gallery three")
    assertEquals(emptyList(), composeRule.onAllNodesWithText(REPEATED).fetchSemanticsNodes())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCloudNextPageFailed() {
    unreachable = 1
    showCloud()
    awaitRetry()
    host.capture("compact_cloud_next_page_failed")
    assertEquals(listOf(null, gid(0, PER_PAGE)), nexts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedPageLoadsAgainOnRetry() {
    unreachable = 1
    showCloud()
    awaitRetry()
    unreachable = null
    composeRule.onNodeWithText(host.string(R.string.action_retry)).performClick()
    host.awaitUntil { favorites().size == OLDEST + 2 }
    assertEquals(
      listOf(null, gid(0, PER_PAGE), gid(0, PER_PAGE), gid(1, PER_PAGE), gid(2, PER_PAGE)),
      nexts(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theLastPageLoadsThePagesBeforeIt() {
    showCloud()
    host.awaitUntil { favorites().size == OLDEST + 1 }
    site.requests.clear()
    host.expandFab()
    host.tapFab(2)
    host.awaitUntil { favorites().size == OLDEST + 1 }
    assertEquals(listOf("1-0", gid(3, 1), gid(2, 1), gid(1, 1)), prevs())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPullAtTheStartReloadsTheCategoryFromTheStart() {
    showCloud()
    host.awaitUntil { favorites().size == OLDEST + 1 }
    site.requests.clear()
    pull(FIRST_GALLERY)
    host.awaitUntil { favorites().isNotEmpty() }
    assertEquals(
      "https://e-hentai.org/favorites.php?favcat=$CATEGORY",
      favorites().first().url.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPullRetriesAFailedPageBefore() {
    showCloud()
    host.awaitUntil { favorites().size == OLDEST + 1 }
    unreachable = 2
    host.expandFab()
    site.requests.clear()
    host.tapFab(2)
    host.awaitUntil { favorites().size == 2 }
    assertEquals(listOf("1-0", gid(3, 1)), prevs())
    unreachable = null
    site.requests.clear()
    pull(FIRST_GALLERY)
    host.awaitUntil { favorites().isNotEmpty() }
    assertEquals(gid(3, 1), prevs().first())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocalPages() {
    runBlocking {
      // One at a time, so each is newer than the one before.
      MANY_LOCAL.forEach {
        EhDB.putLocalFavorites(it)
        Thread.sleep(2)
      }
    }
    Settings.hasSignedIn.value = false
    Settings.recentFavCat = FAV_CAT_LOCAL
    host.show(MANY_LOCAL.last().title!!) { FavouritesScreen(navigator) }
    val total = MANY_LOCAL.size + LOCAL_FAVORITES.size
    list(MANY_LOCAL.last().title!!).performScrollToIndex(total - 1)
    host.awaitIdle()
    host.awaitText(LOCAL_FAVORITES.last().title!!)
    host.capture("compact_local_pages")
    assertEquals(emptyList(), favorites())
  }

  private fun showCloud() {
    Settings.hasSignedIn.value = true
    Settings.recentFavCat = CATEGORY
    host.show { FavouritesScreen(navigator) }
  }

  /** The list's grid, which shows [title] when it opens. */
  private fun list(title: String) =
    composeRule.onAllNodes(hasScrollToIndexAction() and hasAnyDescendant(hasText(title))).onLast()

  /** Pulls the list down from its start. */
  private fun pull(title: String) {
    list(title).performScrollToIndex(0)
    host.awaitIdle()
    list(title).performTouchInput { swipeDown() }
    host.awaitIdle()
  }

  /** Waits for the first page and the failed next one, then scrolls to the retry button below. */
  private fun awaitRetry() {
    host.awaitUntil { favorites().size == 2 }
    list(FIRST_GALLERY).performScrollToIndex(PER_PAGE)
    host.awaitText(host.string(R.string.action_retry))
  }

  private fun HttpRequestData.isFavorites() =
    url.host == "e-hentai.org" && url.encodedPath == "/favorites.php"

  private fun favorites() = site.requests.filter { it.isFavorites() }

  private fun nexts() = favorites().map { it.url.parameters["next"] }

  private fun prevs() = favorites().map { it.url.parameters["prev"] }
}
