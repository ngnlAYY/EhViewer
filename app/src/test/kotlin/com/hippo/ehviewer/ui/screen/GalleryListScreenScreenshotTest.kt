package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.rememberDrawerState2
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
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
import androidx.navigation.NavOptions
import androidx.navigation.Navigator
import com.ehviewer.core.database.model.QuickSearch
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.component.LocalSideSheetState
import com.ehviewer.core.ui.component.MutableSideSheet
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_IMAGE_SEARCH
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.LocalDrawerHandle
import com.hippo.ehviewer.ui.LocalNavDrawerState
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.DestinationsNavOptionsBuilder
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import com.ramcosta.composedestinations.spec.Direction
import kotlin.concurrent.thread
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

/** How long a test waits for the list or the database. */
private const val WAIT_MILLIS = 5_000L

/** Longer than the side sheet's open and close animations. */
private const val SHEET_MILLIS = 1_000L

/**
 * The home list's quick search when it saves progress: the name ends with where the list resumes,
 * one past the first gallery's id, as the site's `next` reads it. A second add of the same query
 * and progress is a duplicate.
 */
private const val ADDED = "Homepage@3000002"

/** An image search's hash: a list mode that cannot be a quick search. */
private const val IMAGE_HASH = "0123456789abcdef0123456789abcdef01234567"

/**
 * Screenshot and interaction gate for [GalleryListScreen] (ADR 0009: render-only refactors keep
 * pixels and interactions), rendered by [ScreenshotHost] inside the side sheet `MainActivity` gives
 * it.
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

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  /** Where the screen navigated, in order. */
  private val routes = mutableListOf<String>()

  private val navigator =
    object : DestinationsNavigator by EmptyDestinationsNavigator {
      override fun navigate(
        direction: Direction,
        builder: DestinationsNavOptionsBuilder.() -> Unit,
      ) {
        routes += direction.route
      }

      override fun navigate(
        direction: Direction,
        navOptions: NavOptions?,
        navigatorExtras: Navigator.Extras?,
      ) {
        routes += direction.route
      }
    }

  private var savedProgress = false

  @Before
  fun prepare() {
    // On a device the download manager starts off the main thread, and it checks that it does.
    thread { DownloadManager.hashCode() }.join()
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
    openSheet()
    host.capture("compact_quick_search_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchReadme() {
    showHome()
    openSheet()
    composeRule.onNodeWithContentDescription(string(R.string.readme)).performClick()
    host.capture("compact_quick_search_readme")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchAdd() {
    showHome()
    openSheet()
    tapAdd()
    host.capture("compact_quick_search_add")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchNameEmpty() {
    showHome()
    openSheet()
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
    openSheet()
    tapAdd()
    composeRule.onNodeWithText(string(R.string.save_progress)).performClick()
    confirm()
    awaitText(ADDED)
    host.capture("compact_quick_search_added")
    assertEquals(listOf(ADDED), savedNames())
    assertTrue(Settings.qSSaveProgress.value)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDuplicate() {
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = true } }
    showHome()
    openSheet()
    tapAdd()
    confirm()
    awaitText(ADDED)
    tapAdd()
    awaitText(string(R.string.duplicate_quick_search, ADDED))
    host.capture("compact_quick_search_duplicate")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDuplicateName() {
    runBlocking { Settings.withMutableSnapshot { it[Settings.qSSaveProgress] = false } }
    insertQuickSearches("Alpha" to ListUrlBuilder(keyword = "alpha"))
    showHome()
    openSheet()
    awaitText("Alpha")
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
    openSheet()
    awaitText("Gamma")
    host.capture("compact_quick_searches")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedQuickSearches() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Gamma")
    host.capture("expanded_quick_searches")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchDelete() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Beta")
    swipe("Beta")
    awaitText(string(R.string.delete_quick_search, "Beta"))
    host.capture("compact_quick_search_delete")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun confirmedDeleteRemovesTheQuickSearchAndRenumbersTheRest() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Beta")
    swipe("Beta")
    awaitText(string(R.string.delete_quick_search, "Beta"))
    composeRule.onNodeWithText(string(R.string.delete)).performClick()
    awaitIdle()
    assertEquals(listOf("Alpha" to 0, "Gamma" to 1), saved().map { it.name to it.position })
    assertEquals(0, composeRule.onAllNodesWithText("Beta").fetchSemanticsNodes().size)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun cancelledDeleteKeepsTheQuickSearch() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Beta")
    swipe("Beta")
    awaitText(string(R.string.delete_quick_search, "Beta"))
    composeRule.onNodeWithText(string(android.R.string.cancel)).performClick()
    awaitIdle()
    assertEquals(listOf("Alpha", "Beta", "Gamma"), savedNames())
    host.capture("compact_quick_search_delete_cancelled")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchOpened() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Beta")
    site.requests.clear()
    composeRule.onNode(hasText("Beta") and hasClickAction()).performClick()
    awaitRequest()
    awaitText("Sample gallery one")
    host.capture("compact_quick_search_opened")
    assertTrue(
      site.requests.single().url.toString().contains("f_search=beta"),
      site.requests.toString(),
    )
    assertEquals(emptyList(), routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun whatsHotOpensAQuickSearchAsAnotherList() {
    insertSamples()
    show { WhatshotScreen(navigator) }
    openSheet()
    awaitText("Beta")
    site.requests.clear()
    composeRule.onNode(hasText("Beta") and hasClickAction()).performClick()
    awaitIdle()
    assertEquals(1, routes.size, routes.toString())
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun draggingAQuickSearchSavesTheNewOrder() {
    insertSamples()
    showHome()
    openSheet()
    awaitText("Gamma")
    val rows = composeRule.onAllNodesWithText("Alpha").fetchSemanticsNodes()
    val rowHeight = rows.single().boundsInRoot.height
    handle("Alpha").performTouchInput {
      down(center)
      repeat(10) { moveBy(Offset(0F, rowHeight * 1.5F / 10)) }
      up()
    }
    awaitIdle()
    composeRule.mainClock.advanceTimeBy(SHEET_MILLIS)
    awaitIdle()
    assertEquals(listOf("Beta", "Alpha", "Gamma"), savedNames())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactQuickSearchImageSearch() {
    show { GalleryListScreen(ListUrlBuilder(MODE_IMAGE_SEARCH, hash = IMAGE_HASH), navigator) }
    openSheet()
    tapAdd()
    awaitText(string(R.string.image_search_not_quick_search))
    host.capture("compact_quick_search_image_search")
    assertEquals(emptyList(), savedNames())
  }

  private fun showHome() = show { HomePageScreen(navigator) }

  /** Renders [screen] inside the side sheet and drawer handle `MainActivity` provides. */
  private fun show(screen: @Composable AnimatedVisibilityScope.() -> Unit) {
    host.show(LocalNavDrawerState provides DrawerState(DrawerValue.Closed)) {
      val sheet = rememberDrawerState2(DrawerValue.Closed)
      val handle = remember { mutableStateListOf<Long>() }
      CompositionLocalProvider(
        LocalSideSheetState provides sheet,
        LocalDrawerHandle provides handle,
      ) {
        MutableSideSheet(drawerState = sheet, modifier = Modifier, enabled = handle.isNotEmpty()) {
          screen()
        }
      }
    }
    awaitText("Sample gallery one")
  }

  private fun openSheet() {
    composeRule.onNodeWithContentDescription(string(R.string.quick_search)).performClick()
    composeRule.mainClock.advanceTimeBy(SHEET_MILLIS)
    awaitIdle()
  }

  private fun tapAdd() {
    composeRule.onNodeWithContentDescription(string(R.string.add)).performClick()
    awaitIdle()
  }

  private fun confirm() {
    composeRule.onNodeWithText(string(android.R.string.ok)).performClick()
    awaitIdle()
  }

  private fun swipe(name: String) {
    composeRule.onNode(hasText(name) and hasClickAction()).performTouchInput {
      swipeLeft(startX = centerX, endX = left)
    }
    awaitIdle()
  }

  /** The dialog's text field; the search bar has another. */
  private fun dialogField() = composeRule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))

  /** A quick search's drag handle, inside its row. */
  private fun handle(name: String) =
    composeRule
      .onNode(hasText(name) and hasClickAction())
      .onChildren()
      .filterToOne(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))

  /** Runs the main looper until the screen's work that hops from the IO dispatcher has landed. */
  private fun awaitIdle() {
    repeat(20) {
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
  }

  private fun awaitText(text: String) = awaitUntil {
    composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
  }

  private fun awaitRequest() = awaitUntil { site.requests.isNotEmpty() }

  private fun awaitUntil(condition: () -> Boolean) {
    val end = System.currentTimeMillis() + WAIT_MILLIS
    while (!condition()) {
      check(System.currentTimeMillis() < end) { "Timed out" }
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
    awaitIdle()
  }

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

  private fun string(id: Int, vararg args: Any) = composeRule.activity.getString(id, *args)
}
