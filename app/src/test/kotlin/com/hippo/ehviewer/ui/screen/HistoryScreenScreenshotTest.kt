package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.paging.PagingSource
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.LocalDrawerHandle
import com.hippo.ehviewer.ui.LocalNavDrawerState
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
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

private const val SCREENSHOTS = "src/test/screenshots/history"

/** How long a test waits for the database's thread. */
private const val WAIT_MILLIS = 5_000L

/** The time between two stored visits. */
private const val VISIT_GAP_MILLIS = 5L

/** More rows than any test stores. */
private const val PAGE_SIZE = 20

/**
 * Screenshot gate for [HistoryScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. The history lives in the
 * host build's `eh.db`; each test stores the galleries it shows and clears the history afterwards,
 * as the sandbox outlives a test. Thumbnails come from [FakeImageLoader].
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class HistoryScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  /** The app loads the downloads off the main thread when it starts; the thumbnails read them. */
  @Before
  fun loadDownloads() {
    runBlocking(Dispatchers.IO) { DownloadManager.downloadInfoList }
  }

  /** Clears the history and the searches the tests applied, which the search bar recorded. */
  @After
  fun clearHistory() {
    runBlocking {
      EhDB.clearHistoryInfo()
      SearchHistory.clear()
    }
  }

  private fun showScreen(restoration: StateRestorationTester? = null) {
    host.show(
      LocalNavDrawerState provides DrawerState(DrawerValue.Closed),
      LocalDrawerHandle provides mutableStateListOf(),
      restoration = restoration,
    ) {
      HistoryScreen(EmptyDestinationsNavigator)
    }
  }

  private fun waitForText(text: String) =
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

  /** Three galleries, read oldest first, so the newest shows on top. */
  private fun showHistory(restoration: StateRestorationTester? = null) {
    runBlocking {
      for (gallery in GALLERIES) {
        EhDB.putHistoryInfo(gallery)
        // The store times each visit in milliseconds; keep the visits apart.
        delay(VISIT_GAP_MILLIS)
      }
    }
    showScreen(restoration)
    waitForText(GALLERIES.first().title!!)
  }

  private fun waitForNoText(text: String) =
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isEmpty()
    }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactEmpty() {
    showScreen()
    host.capture("compact_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactHistory() {
    showHistory()
    host.capture("compact_history")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedHistory() {
    showHistory()
    host.capture("expanded_history")
  }

  /** The search bar's trailing button, which clears the history, comes after the rows. */
  private fun clearAllButton(): SemanticsNodeInteraction {
    val count = composeRule.onAllNodes(hasClickAction()).fetchSemanticsNodes().size
    return composeRule.onAllNodes(hasClickAction())[count - 1]
  }

  private fun search(keyword: String) {
    val field = composeRule.onNode(hasSetTextAction())
    field.performClick()
    field.performTextInput(keyword)
    field.performImeAction()
    composeRule.waitForIdle()
  }

  /** Replaces the search field's text, which the bar keeps after a search, and applies it. */
  private fun searchInstead(keyword: String) {
    val field = composeRule.onNode(hasSetTextAction())
    field.performClick()
    field.performTextReplacement(keyword)
    field.performImeAction()
    composeRule.waitForIdle()
  }

  private fun storedHistory() = runBlocking {
    (EhDB.historyLazyList.load(PagingSource.LoadParams.Refresh(null, PAGE_SIZE, false))
        as PagingSource.LoadResult.Page)
      .data
      .map { it.gid }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClearConfirmation() {
    showHistory()
    clearAllButton().performClick()
    host.capture("compact_clear_confirmation")
    composeRule.onNodeWithText("Cancel").performClick()
    composeRule.waitForIdle()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCleared() {
    showHistory()
    clearAllButton().performClick()
    composeRule.onNodeWithText("Clear all").performClick()
    waitForText("Viewed galleries will be shown here")
    assertEquals(emptyList(), storedHistory())
    host.capture("compact_cleared")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearchMatch() {
    showHistory()
    search("Third")
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText("First sample gallery").fetchSemanticsNodes().isEmpty()
    }
    host.capture("compact_search_match")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearchNoMatch() {
    showHistory()
    search("nothing")
    waitForText("The World is Big and the panda sit alone")
    host.capture("compact_search_no_match")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSwipeDeleted() {
    showHistory()
    composeRule
      .onNode(
        hasText("First sample gallery") and
          SemanticsMatcher.keyIsDefined(SemanticsActions.OnLongClick)
      )
      .performTouchInput {
        swipeLeft()
      }
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText("First sample gallery").fetchSemanticsNodes().isEmpty()
    }
    assertEquals(listOf(1003L, 1002L), storedHistory())
    host.capture("compact_swipe_deleted")
  }

  /**
   * The list's pager outlives a recreated screen. The original's pager kept reading the first
   * screen's keyword, so a search after recreation listed the old keyword's matches; it now reads
   * the current screen's state.
   */
  @Test
  @Config(qualifiers = COMPACT)
  fun aRecreatedScreenSearchesWithItsNewKeyword() {
    val restoration = StateRestorationTester(composeRule)
    showHistory(restoration)
    search("Third")
    waitForNoText("First sample gallery")
    restoration.emulateSavedInstanceStateRestore()
    waitForText("Third sample gallery")
    composeRule.onAllNodesWithText("First sample gallery").assertCountEquals(0)
    searchInstead("First")
    waitForNoText("Third sample gallery")
    waitForText("First sample gallery")
  }

  private companion object {
    val GALLERIES =
      listOf(
        BaseGalleryInfo(
          gid = 1001,
          token = "aaaaaaaaaa",
          thumbKey = "aa/aa/aaaaaaaaaa-1001-250-350-jpg_250.jpg",
          title = "First sample gallery",
          category = EhUtils.DOUJINSHI,
          posted = "2026-11-01 10:00",
          uploader = "uploader one",
          rating = 4.5f,
          pages = 24,
          simpleLanguage = "EN",
        ),
        BaseGalleryInfo(
          gid = 1002,
          token = "bbbbbbbbbb",
          thumbKey = "bb/bb/bbbbbbbbbb-1002-250-350-jpg_250.jpg",
          title = "Second sample gallery with a title long enough to wrap onto a second line",
          category = EhUtils.MANGA,
          posted = "2026-11-02 11:30",
          uploader = "uploader two",
          rating = 3.0f,
          pages = 180,
        ),
        BaseGalleryInfo(
          gid = 1003,
          token = "cccccccccc",
          thumbKey = "cc/cc/cccccccccc-1003-250-350-jpg_250.jpg",
          title = "Third sample gallery",
          category = EhUtils.NON_H,
          posted = "2026-11-03 12:45",
          uploader = "uploader three",
          disowned = true,
          rating = 2.5f,
          pages = 7,
          simpleLanguage = "JA",
        ),
      )
  }
}
