package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.KeepRemembered
import com.hippo.ehviewer.ui.RegisterHostActivity
import io.ktor.http.Url
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/gallery_list"

/** What the list keeps in the data store while it shows: the search's category and options. */
private val REMEMBERED = arrayOf("SearchCategory", "AdvancedSearchOption")

/** The home list's pages run from 0, the newest (the sample page), to this one, the oldest. */
private const val OLDEST = 3

/** Galleries on each sample page. */
private const val PER_PAGE = 4

/** The [item]th gallery id (1 to 4) on list page [page]; pages after the first shift the ids. */
private fun gid(page: Int, item: Int) =
  if (page == 0) "300000$item" else "3%03d0%d".format(page, item)

/**
 * List page [page] with the sample page's galleries; [linked] adds the site's links to the pages
 * before and after it, as the home list has and a toplist does not.
 */
private fun listPage(page: Int, linked: Boolean): String {
  val sample = FakeSite.page("gallery_list.html")
  val shifted = sample.replace(Regex("300000(\\d)")) { gid(page, it.groupValues[1].toInt()) }
  if (!linked) return shifted
  val links = buildString {
    if (page > 0)
      append("<a id=\"uprev\" href=\"https://e-hentai.org/?prev=${gid(page, 1)}\">&lt;</a>")
    if (page < OLDEST) {
      append("<a id=\"unext\" href=\"https://e-hentai.org/?next=${gid(page, PER_PAGE)}\">&gt;</a>")
    }
  }
  return shifted.replace("</body>", "$links</body>")
}

/**
 * The home list page a request asks for: the one after the page ending with `next`, the one before
 * the page starting with `prev`, the oldest for `prev=1`, otherwise the newest.
 */
private fun requestedPage(url: Url): Int? {
  val next = url.parameters["next"]
  val prev = url.parameters["prev"]
  return when {
    next != null -> (0 until OLDEST).firstOrNull { gid(it, PER_PAGE) == next }?.plus(1)
    prev == "1" -> OLDEST
    prev != null -> (1..OLDEST).firstOrNull { gid(it, 1) == prev }?.minus(1)
    else -> 0
  }
}

/**
 * Screenshot and interaction gate for [GalleryListScreen]'s paging (ADR 0009: render-only refactors
 * keep pixels and interactions): the pages a list loads after, before and around the one it shows,
 * and a page that fails to load.
 *
 * The baselines were recorded before paging moved to Rust. The home list's pages link to each other
 * as the site's do; toplist pages are numbered. Each test checks the addresses the list loads.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryListPagingScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** A home list page the site cannot reach, as if the connection dropped. */
  private var unreachable: Int? = null

  private val site = FakeSite { request ->
    val url = request.url
    when {
      url.host != "e-hentai.org" -> null
      url.parameters["tl"] != null ->
        listPage(url.parameters["p"]?.toIntOrNull() ?: 0, linked = false)
      else -> requestedPage(url)?.takeIf { it != unreachable }?.let { listPage(it, linked = true) }
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(KeepRemembered(*REMEMBERED))
      .around(site)
      .around(composeRule)

  private val host = ListScreenHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNextPages() {
    showHome()
    host.awaitUntil { site.requests.size == OLDEST + 1 }
    list().performScrollToIndex((OLDEST + 1) * PER_PAGE - 1)
    host.awaitIdle()
    host.capture("compact_next_pages")
    assertEquals(listOf(null, gid(0, PER_PAGE), gid(1, PER_PAGE), gid(2, PER_PAGE)), nexts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNextPageFailed() {
    unreachable = 1
    showHome()
    awaitRetry()
    host.capture("compact_next_page_failed")
    assertEquals(listOf(null, gid(0, PER_PAGE)), nexts())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedPageLoadsAgainOnRetry() {
    unreachable = 1
    showHome()
    awaitRetry()
    unreachable = null
    composeRule.onNodeWithText(host.string(R.string.action_retry)).performClick()
    host.awaitUntil { site.requests.size == OLDEST + 2 }
    assertEquals(
      listOf(null, gid(0, PER_PAGE), gid(0, PER_PAGE), gid(1, PER_PAGE), gid(2, PER_PAGE)),
      nexts(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theLastPageLoadsThePagesBeforeIt() {
    showHome()
    host.awaitUntil { site.requests.size == OLDEST + 1 }
    site.requests.clear()
    host.expandFab()
    host.tapFab(3)
    host.awaitUntil { site.requests.size == OLDEST + 1 }
    assertEquals(
      listOf("1", gid(3, 1), gid(2, 1), gid(1, 1)),
      site.requests.map { it.url.parameters["prev"] },
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPullAtTheStartReloadsTheListFromTheStart() {
    showHome()
    host.awaitUntil { site.requests.size == OLDEST + 1 }
    site.requests.clear()
    pull()
    host.awaitUntil { site.requests.isNotEmpty() }
    val first = site.requests.first().url
    assertEquals(listOf(null, null), listOf(first.parameters["next"], first.parameters["prev"]))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPullRetriesAFailedPageBefore() {
    showHome()
    host.awaitUntil { site.requests.size == OLDEST + 1 }
    unreachable = 2
    site.requests.clear()
    host.expandFab()
    host.tapFab(3)
    host.awaitUntil { site.requests.size == 2 }
    assertEquals(listOf("1", gid(3, 1)), site.requests.map { it.url.parameters["prev"] })
    unreachable = null
    site.requests.clear()
    pull()
    host.awaitUntil { site.requests.isNotEmpty() }
    assertEquals(gid(3, 1), site.requests.first().url.parameters["prev"])
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aToplistLoadsThePagesAfterIt() {
    showToplist()
    val pages = site.requests.map { it.url.parameters["p"] }
    assertTrue(pages.size >= 3, pages.toString())
    assertEquals(listOf(null) + (1 until pages.size).map(Int::toString), pages)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aChosenToplistPageLoadsThePagesAroundIt() {
    showToplist()
    host.expandFab()
    host.tapFab(1)
    host.awaitText(host.string(R.string.go_to))
    site.requests.clear()
    host.dialogField().performTextInput("5")
    host.confirm()
    host.awaitUntil { site.requests.size >= 3 }
    val pages = site.requests.map { it.url.parameters["p"] }
    assertEquals("4", pages.first(), pages.toString())
    assertTrue("3" in pages && "5" in pages, pages.toString())
    assertEquals(pages.distinct(), pages)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theToplistsLastPageLoadsOnlyThePagesBeforeIt() {
    showToplist()
    host.expandFab()
    site.requests.clear()
    host.tapFab(2)
    host.awaitUntil { site.requests.size >= 2 }
    val pages = site.requests.map { it.url.parameters["p"]?.toInt() }
    assertEquals(TOPLIST_PAGES - 1, pages.first(), pages.toString())
    assertTrue(TOPLIST_PAGES - 2 in pages, pages.toString())
    assertTrue(pages.drop(1).all { it != null && it < TOPLIST_PAGES - 1 }, pages.toString())
  }

  private fun showHome() = host.show { HomePageScreen(navigator) }

  private fun showToplist() = host.show { ToplistScreen(navigator) }

  /** The list's grid; every sample page names its first gallery the same. */
  private fun list() =
    composeRule
      .onAllNodes(hasScrollToIndexAction() and hasAnyDescendant(hasText(FIRST_GALLERY)))
      .onLast()

  /** Pulls the list down from its start. */
  private fun pull() {
    list().performScrollToIndex(0)
    host.awaitIdle()
    list().performTouchInput { swipeDown() }
    host.awaitIdle()
  }

  /** Waits for the first page and the failed next one, then scrolls to the retry button below. */
  private fun awaitRetry() {
    host.awaitUntil { site.requests.size == 2 }
    list().performScrollToIndex(PER_PAGE)
    host.awaitText(host.string(R.string.action_retry))
  }

  private fun nexts() = site.requests.map { it.url.parameters["next"] }
}
