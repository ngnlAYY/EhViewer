package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.component.FAB_ANIMATE_TIME
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_TAG
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_UPLOADER
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.KeepRemembered
import com.hippo.ehviewer.ui.RegisterHostActivity
import kotlin.test.assertEquals
import kotlin.test.assertTrue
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

private const val SCREENSHOTS = "src/test/screenshots/gallery_list"

/** What the list keeps in the data store while it shows: the search's category and options. */
private val REMEMBERED = arrayOf("SearchCategory", "AdvancedSearchOption")

/** Longer than the action buttons' expand and collapse animations. */
private const val FAB_MILLIS = FAB_ANIMATE_TIME * 3L

/** Wider than any action button; the list's rows span the screen. */
private const val FAB_MAX_WIDTH_DP = 100

/**
 * A list page from the site: page 0 is the sample page; later toplist pages shift its gallery ids,
 * so pages the list loads ahead never repeat a gallery.
 */
private fun sitePage(page: Int): String {
  val sample = FakeSite.page("gallery_list.html")
  if (page == 0) return sample
  return sample.replace(Regex("300000(\\d)")) { "3%03d0%s".format(page, it.groupValues[1]) }
}

/**
 * Screenshot and interaction gate for [GalleryListScreen]'s list query (ADR 0009: render-only
 * refactors keep pixels and interactions): titles, the search, the toplist sheet and the action
 * buttons, rendered by [ListScreenHost].
 *
 * The baselines were recorded before these steps moved to Rust. Lists load from [FakeSite]'s sample
 * page; each test checks the address the step loads. The search history and the data store values
 * the list remembers are put back after each test.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryListQueryScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  private val site = FakeSite { request ->
    val page = request.url.parameters["p"]?.toIntOrNull() ?: 0
    sitePage(page).takeIf { request.url.host == "e-hentai.org" }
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

  private var recentToplist = ""

  @Before
  fun prepare() {
    recentToplist = Settings.recentToplist
    runBlocking { SearchHistory.clear() }
  }

  @After
  fun restore() {
    Settings.recentToplist = recentToplist
    runBlocking { SearchHistory.clear() }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactToplist() {
    showToplist()
    host.capture("compact_toplist")
    assertEquals("11", site.requests.first().url.parameters["tl"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactToplistSheet() {
    showToplist()
    host.openSheet()
    host.capture("compact_toplist_sheet")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedToplistSheet() {
    showToplist()
    host.openSheet()
    host.capture("expanded_toplist_sheet")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactToplistPicked() {
    showToplist()
    host.openSheet()
    site.requests.clear()
    composeRule
      .onNode(hasText(host.string(R.string.toplist_pastyear)) and hasClickAction())
      .performClick()
    awaitRequest()
    composeRule.mainClock.advanceTimeBy(SHEET_MILLIS)
    host.awaitText(FIRST_GALLERY)
    host.capture("compact_toplist_picked")
    assertEquals("12", site.requests.first().url.parameters["tl"], site.requests.toString())
    assertEquals("12", Settings.recentToplist)
    assertEquals(emptyList(), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactWhatsHot() {
    host.show { WhatshotScreen(navigator) }
    host.capture("compact_whats_hot")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSubscription() {
    host.show { SubscriptionScreen(navigator) }
    host.capture("compact_subscription")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactUploader() {
    show(ListUrlBuilder(MODE_UPLOADER, keyword = "alice"))
    host.capture("compact_uploader")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTag() {
    show(ListUrlBuilder(MODE_TAG, keyword = "female:glasses"))
    host.capture("compact_tag")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCategory() {
    show(ListUrlBuilder(category = EhUtils.DOUJINSHI))
    host.capture("compact_category")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearched() {
    showHome()
    site.requests.clear()
    search("sample")
    awaitRequest()
    host.awaitText(FIRST_GALLERY)
    host.capture("compact_searched")
    assertEquals(
      ListUrlBuilder(keyword = "sample", category = EhUtils.ALL_CATEGORY).build(),
      site.requests.single().url.toString(),
    )
    assertEquals(emptyList(), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchFromACategoryKeepsTheCategory() {
    show(ListUrlBuilder(category = EhUtils.DOUJINSHI))
    site.requests.clear()
    search("sample")
    awaitRequest()
    assertEquals(
      ListUrlBuilder(keyword = "sample", category = EhUtils.DOUJINSHI).build(),
      site.requests.single().url.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchInSubscriptionsStaysThere() {
    host.show { SubscriptionScreen(navigator) }
    site.requests.clear()
    search("sample")
    awaitRequest()
    assertEquals(
      ListUrlBuilder(
          ListUrlBuilder.MODE_SUBSCRIPTION,
          keyword = "sample",
          category = EhUtils.ALL_CATEGORY,
        )
        .build(),
      site.requests.single().url.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchFromTheToplistOpensAnotherList() {
    showToplist()
    site.requests.clear()
    search("sample")
    host.awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchFromWhatsHotOpensAnotherList() {
    host.show { WhatshotScreen(navigator) }
    site.requests.clear()
    search("sample")
    host.awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFab() {
    showHome()
    expandFab()
    host.capture("compact_fab")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactToplistFab() {
    showToplist()
    expandFab()
    host.capture("compact_toplist_fab")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactWhatsHotFab() {
    host.show { WhatshotScreen(navigator) }
    expandFab()
    host.capture("compact_whats_hot_fab")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun shuffleLoadsTheListFromARandomPlace() {
    showHome()
    expandFab()
    site.requests.clear()
    tapFab(0)
    awaitRequest()
    val range = site.requests.single().url.parameters["range"]
    assertTrue(range == null || range.toInt() in 1 until 100, site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun refreshLoadsTheListFromTheStart() {
    showHome()
    expandFab()
    site.requests.clear()
    tapFab(1)
    awaitRequest()
    assertEquals(ListUrlBuilder().build(), site.requests.single().url.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun pullingTheListLoadsItFromTheStart() {
    showHome()
    site.requests.clear()
    composeRule
      .onAllNodes(hasScrollAction() and hasAnyDescendant(hasText(FIRST_GALLERY)))
      .onLast()
      .performTouchInput { swipeDown() }
    awaitRequest()
    assertEquals(ListUrlBuilder().build(), site.requests.single().url.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun lastPageLoadsTheOldestGalleries() {
    showHome()
    expandFab()
    site.requests.clear()
    tapFab(3)
    awaitRequest()
    assertEquals("1", site.requests.first().url.parameters["prev"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theToplistsLastPageLoadsItsLastPage() {
    showToplist()
    expandFab()
    site.requests.clear()
    tapFab(2)
    awaitRequest()
    assertEquals(
      (TOPLIST_PAGES - 1).toString(),
      site.requests.first().url.parameters["p"],
      site.requests.toString(),
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGoToPage() {
    showToplist()
    expandFab()
    tapFab(1)
    host.awaitText(host.string(R.string.go_to))
    host.capture("compact_go_to_page")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGoToPageInvalid() {
    showToplist()
    expandFab()
    tapFab(1)
    host.awaitText(host.string(R.string.go_to))
    confirm()
    host.awaitText(host.string(R.string.error_invalid_number))
    host.capture("compact_go_to_page_invalid")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactGoToPageOutOfRange() {
    showToplist()
    expandFab()
    tapFab(1)
    host.awaitText(host.string(R.string.go_to))
    dialogField().performTextInput("${TOPLIST_PAGES + 1}")
    confirm()
    host.awaitText(host.string(R.string.error_out_of_range))
    host.capture("compact_go_to_page_out_of_range")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aChosenToplistPageLoads() {
    showToplist()
    expandFab()
    tapFab(1)
    host.awaitText(host.string(R.string.go_to))
    site.requests.clear()
    dialogField().performTextInput(" 5 ")
    confirm()
    awaitRequest()
    assertEquals("4", site.requests.first().url.parameters["p"], site.requests.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aChosenDateSeeksTheList() {
    showHome()
    expandFab()
    tapFab(2)
    host.awaitIdle()
    composeRule.onNodeWithContentDescription("Switch to text input mode").performClick()
    host.awaitIdle()
    site.requests.clear()
    dialogField().performTextInput("01022020")
    confirm()
    awaitRequest()
    assertEquals(
      "2020-01-02",
      site.requests.first().url.parameters["seek"],
      site.requests.toString(),
    )
  }

  private fun showHome() = host.show { HomePageScreen(navigator) }

  private fun showToplist() = host.show { ToplistScreen(navigator) }

  private fun show(builder: ListUrlBuilder) = host.show { GalleryListScreen(builder, navigator) }

  /** Opens the search bar, types [text] and applies it as the keyboard's search key does. */
  private fun search(text: String) {
    val field = composeRule.onNode(hasSetTextAction())
    field.performClick()
    host.awaitIdle()
    field.performTextReplacement(text)
    field.performImeAction()
    host.awaitIdle()
  }

  /** The action buttons: the small ones top to bottom, in the order the screen adds them. */
  private fun fabs(): List<SemanticsNode> {
    val root = composeRule.onRoot().fetchSemanticsNode().boundsInRoot
    val maxWidth = FAB_MAX_WIDTH_DP * composeRule.density.density
    return composeRule
      .onAllNodes(
        SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and hasClickAction()
      )
      .fetchSemanticsNodes()
      .filter { it.boundsInRoot.top > root.height / 2 && it.boundsInRoot.width < maxWidth }
      .sortedBy { it.boundsInRoot.top }
  }

  private fun expandFab() {
    val main = fabs().maxBy { it.boundsInRoot.width }
    composeRule.onNode(SemanticsMatcher("node ${main.id}") { it.id == main.id }).performClick()
    composeRule.mainClock.advanceTimeBy(FAB_MILLIS)
    host.awaitIdle()
  }

  /** Taps the [index]th small action button, counted from the top. */
  private fun tapFab(index: Int) {
    val buttons = fabs()
    val main = buttons.maxBy { it.boundsInRoot.width }
    val button = (buttons - main)[index]
    composeRule.onNode(SemanticsMatcher("node ${button.id}") { it.id == button.id }).performClick()
    host.awaitIdle()
  }

  /** The dialog's text field; the search bar has another. */
  private fun dialogField() = composeRule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))

  private fun confirm() {
    composeRule.onNodeWithText(host.string(android.R.string.ok)).performClick()
    host.awaitIdle()
  }

  private fun awaitRequest() = host.awaitUntil { site.requests.isNotEmpty() }
}
