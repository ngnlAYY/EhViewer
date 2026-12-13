package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.filterToOne
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onChildren
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import com.ehviewer.core.database.model.QuickSearch
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_IMAGE_SEARCH
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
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

/**
 * The home list's quick search when it saves progress: the name ends with where the list resumes,
 * one past the first gallery's id, as the site's `next` reads it. A second add of the same query
 * and progress is a duplicate.
 */
private const val ADDED = "Homepage@3000002"

/** An image search's hash: a list mode that cannot be a quick search. */
private const val IMAGE_HASH = "0123456789abcdef0123456789abcdef01234567"

/**
 * Screenshot and interaction gate for [GalleryListScreen]'s quick searches (ADR 0009: render-only
 * refactors keep pixels and interactions), rendered by [ListScreenHost].
 *
 * The baselines were recorded before the quick searches' steps moved to Rust. The list loads
 * through the real exchange plan and parser from [FakeSite]'s sample page, so no test reaches the
 * network; thumbnails are [FakeImageLoader]'s. Quick searches live in the host build's database and
 * are cleared before and after each test.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryListScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  private val site = FakeSite { request ->
    FakeSite.page("gallery_list.html").takeIf { request.url.host == "e-hentai.org" }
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

  private var savedProgress = false

  @Before
  fun prepare() {
    savedProgress = Settings.qSSaveProgress.value
    runBlocking { clearQuickSearches() }
  }

  @After
  fun restore() {
    runBlocking { clearQuickSearches() }
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = savedProgress } }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactList() {
    showHome()
    host.capture("compact_list")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchEmpty() {
    showHome()
    host.openSheet()
    host.capture("compact_quick_search_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchReadme() {
    showHome()
    host.openSheet()
    composeRule.onNodeWithContentDescription(string(R.string.readme)).performClick()
    host.capture("compact_quick_search_readme")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchAdd() {
    showHome()
    host.openSheet()
    tapAdd()
    host.capture("compact_quick_search_add")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchNameEmpty() {
    showHome()
    host.openSheet()
    tapAdd()
    dialogField().performTextClearance()
    confirm()
    host.capture("compact_quick_search_name_empty")
    assertEquals(emptyList(), savedNames())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchAdded() {
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = false } }
    showHome()
    host.openSheet()
    tapAdd()
    composeRule.onNodeWithText(string(R.string.save_progress)).performClick()
    confirm()
    host.awaitText(ADDED)
    host.capture("compact_quick_search_added")
    assertEquals(listOf(ADDED), savedNames())
    assertTrue(Settings.qSSaveProgress.value)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDuplicate() {
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = true } }
    showHome()
    host.openSheet()
    tapAdd()
    confirm()
    host.awaitText(ADDED)
    tapAdd()
    host.awaitText(string(R.string.duplicate_quick_search, ADDED))
    host.capture("compact_quick_search_duplicate")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDuplicateName() {
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = false } }
    insertQuickSearches("Alpha" to ListUrlBuilder(keyword = "alpha"))
    showHome()
    host.openSheet()
    host.awaitText("Alpha")
    tapAdd()
    val field = dialogField()
    field.performTextClearance()
    field.performTextInput("Alpha")
    confirm()
    host.capture("compact_quick_search_duplicate_name")
    assertEquals(listOf("Alpha"), savedNames())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearches() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Gamma")
    host.capture("compact_quick_searches")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedQuickSearches() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Gamma")
    host.capture("expanded_quick_searches")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDelete() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Beta")
    swipe("Beta")
    host.awaitText(string(R.string.delete_quick_search, "Beta"))
    host.capture("compact_quick_search_delete")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun confirmedDeleteRemovesTheQuickSearchAndRenumbersTheRest() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Beta")
    swipe("Beta")
    host.awaitText(string(R.string.delete_quick_search, "Beta"))
    composeRule.onNodeWithText(string(R.string.delete)).performClick()
    host.awaitIdle()
    assertEquals(listOf("Alpha" to 0, "Gamma" to 1), saved().map { it.name to it.position })
    assertEquals(0, composeRule.onAllNodesWithText("Beta").fetchSemanticsNodes().size)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun cancelledDeleteKeepsTheQuickSearch() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Beta")
    swipe("Beta")
    host.awaitText(string(R.string.delete_quick_search, "Beta"))
    composeRule.onNodeWithText(string(android.R.string.cancel)).performClick()
    host.awaitIdle()
    assertEquals(listOf("Alpha", "Beta", "Gamma"), savedNames())
    host.capture("compact_quick_search_delete_cancelled")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchOpened() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Beta")
    site.requests.clear()
    composeRule.onNode(hasText("Beta") and hasClickAction()).performClick()
    awaitRequest()
    host.awaitText(FIRST_GALLERY)
    host.capture("compact_quick_search_opened")
    assertTrue(
      site.requests.single().url.toString().contains("f_search=beta"),
      site.requests.toString(),
    )
    assertEquals(emptyList(), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun whatsHotOpensAQuickSearchAsAnotherList() {
    insertSamples()
    host.show { WhatshotScreen(navigator) }
    host.openSheet()
    host.awaitText("Beta")
    site.requests.clear()
    composeRule.onNode(hasText("Beta") and hasClickAction()).performClick()
    host.awaitIdle()
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun draggingAQuickSearchSavesTheNewOrder() {
    insertSamples()
    showHome()
    host.openSheet()
    host.awaitText("Gamma")
    val rows = composeRule.onAllNodesWithText("Alpha").fetchSemanticsNodes()
    val rowHeight = rows.single().boundsInRoot.height
    handle("Alpha").performTouchInput {
      down(center)
      repeat(10) { moveBy(Offset(0F, rowHeight * 1.5F / 10)) }
      up()
    }
    host.awaitIdle()
    composeRule.mainClock.advanceTimeBy(SHEET_MILLIS)
    host.awaitIdle()
    assertEquals(listOf("Beta", "Alpha", "Gamma"), savedNames())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchImageSearch() {
    host.show { GalleryListScreen(ListUrlBuilder(MODE_IMAGE_SEARCH, hash = IMAGE_HASH), navigator) }
    host.openSheet()
    tapAdd()
    host.awaitText(string(R.string.image_search_not_quick_search))
    host.capture("compact_quick_search_image_search")
    assertEquals(emptyList(), savedNames())
  }

  private fun showHome() = host.show { HomePageScreen(navigator) }

  private fun tapAdd() {
    composeRule.onNodeWithContentDescription(string(R.string.add)).performClick()
    host.awaitIdle()
  }

  private fun confirm() {
    composeRule.onNodeWithText(string(android.R.string.ok)).performClick()
    host.awaitIdle()
  }

  private fun swipe(name: String) {
    composeRule.onNode(hasText(name) and hasClickAction()).performTouchInput {
      swipeLeft(startX = centerX, endX = left)
    }
    host.awaitIdle()
  }

  /** The dialog's text field; the search bar has another. */
  private fun dialogField() = composeRule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))

  /** A quick search's drag handle, inside its row. */
  private fun handle(name: String) =
    composeRule
      .onNode(hasText(name) and hasClickAction())
      .onChildren()
      .filterToOne(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))

  private fun awaitRequest() = host.awaitUntil { site.requests.isNotEmpty() }

  private fun insertSamples() =
    insertQuickSearches(
      "Alpha" to ListUrlBuilder(keyword = "alpha"),
      "Beta" to ListUrlBuilder(keyword = "beta"),
      "Gamma" to ListUrlBuilder(keyword = "gamma"),
    )

  private fun insertQuickSearches(vararg searches: Pair<String, ListUrlBuilder>) = runBlocking {
    searches.forEachIndexed { index, (name, builder) ->
      EhDB.insertQuickSearch(builder.toQuickSearch(name).apply { position = index })
    }
  }

  private fun saved(): List<QuickSearch> = runBlocking { EhDB.getAllQuickSearch() }

  private fun savedNames() = saved().map { it.name }

  private suspend fun clearQuickSearches() =
    EhDB.getAllQuickSearch().forEach { EhDB.deleteQuickSearch(it) }

  private fun string(id: Int, vararg args: Any) = host.string(id, *args)
}
