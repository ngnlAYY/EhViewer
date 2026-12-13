package com.hippo.ehviewer.ui.settings

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.filter
import androidx.compose.ui.test.filterToOne
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onChildren
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.client.EhFilter
import com.hippo.ehviewer.client.EhFilter.forget
import com.hippo.ehviewer.client.EhFilter.remember
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/filter"

/** How long a test waits for the store's thread. */
private const val WAIT_MILLIS = 5_000L

/**
 * Screenshot gate for [FilterScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. The filters live in the host
 * build's `eh.db` through `EhFilter`; each test adds the filters it shows and removes them
 * afterwards, as the sandbox outlives a test. The tests without a capture check what the store
 * holds after an interaction.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class FilterScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)
  private val added = mutableListOf<Filter>()

  private fun add(mode: FilterMode, text: String, enable: Boolean = true) = runBlocking {
    // Load the store's list first: a filter stored while it loads can appear in it twice.
    EhFilter.filters.await()
    val filter = Filter(mode, text, enable)
    val done = CompletableDeferred<Boolean>()
    filter.remember { done.complete(it) }
    check(done.await()) { "$text was already stored" }
    added += filter
  }

  @After
  fun removeFilters() = runBlocking {
    // The screen may have stored more; remove every filter the store holds.
    for (filter in EhFilter.filters.await().toList()) {
      val done = CompletableDeferred<Unit>()
      filter.forget { done.complete(Unit) }
      done.await()
    }
  }

  private fun showScreen() {
    host.show { FilterScreen(EmptyDestinationsNavigator) }
  }

  private fun showFilters() {
    add(FilterMode.TITLE, "sample title")
    add(FilterMode.TITLE, "another title", enable = false)
    add(FilterMode.UPLOADER, "uploader")
    add(FilterMode.TAG, "female:example")
    add(FilterMode.COMMENTER, "commenter")
    showScreen()
  }

  /**
   * The clickable nodes in tree order: each row with its checkbox and delete button, then the top
   * bar's navigation and help buttons, then the floating button.
   */
  private fun clickable(index: Int): SemanticsNodeInteraction =
    composeRule.onAllNodes(hasClickAction())[index]

  private fun lastClickable(): SemanticsNodeInteraction {
    val count = composeRule.onAllNodes(hasClickAction()).fetchSemanticsNodes().size
    return clickable(count - 1)
  }

  /** The delete button inside the row that shows [text]. */
  private fun deleteButton(text: String): SemanticsNodeInteraction =
    composeRule
      .onNode(hasText(text) and hasClickAction())
      .onChildren()
      .filterToOne(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))

  @Test
  @Config(qualifiers = COMPACT)
  fun compactEmpty() {
    showScreen()
    host.capture("compact_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFilters() {
    showFilters()
    host.capture("compact_filters")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedFilters() {
    showFilters()
    host.capture("expanded_filters")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactHelp() {
    showScreen()
    // With no rows, the navigation button comes first and the help button second.
    clickable(1).performClick()
    host.capture("compact_help")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddDialog() {
    showScreen()
    lastClickable().performClick()
    host.capture("compact_add_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddEmptyText() {
    showScreen()
    lastClickable().performClick()
    composeRule.onNodeWithText("Add").performClick()
    host.capture("compact_add_empty_text")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddExistingText() {
    showFilters()
    lastClickable().performClick()
    // The type field is read-only, so the text field is the only one that takes text.
    composeRule.onNode(hasSetTextAction()).performTextInput("sample title")
    composeRule.onNodeWithText("Add").performClick()
    composeRule.waitForIdle()
    host.capture("compact_add_existing_text")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDeleteConfirmation() {
    showFilters()
    deleteButton("sample title").performClick()
    host.capture("compact_delete_confirmation")
  }

  private fun storedFilters() = runBlocking {
    EhDB.getAllFilter()
  }
    .map { it.mode to it.text to it.enable }

  private fun waitForText(text: String, shown: Boolean) =
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() == shown
    }

  @Test
  @Config(qualifiers = COMPACT)
  fun addingStoresTheFilterAndListsIt() {
    showFilters()
    lastClickable().performClick()
    composeRule.onNode(hasSetTextAction()).performTextInput("new title")
    composeRule.onNodeWithText("Add").performClick()
    waitForText("Add blocker", shown = false)
    waitForText("new title", shown = true)
    assertEquals(true, (FilterMode.TITLE to "new title" to true) in storedFilters())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aRowTapStoresTheFlippedFilter() {
    showFilters()
    val row = composeRule.onNode(hasText("another title") and hasClickAction())
    row.performClick()
    composeRule.waitUntil(WAIT_MILLIS) {
      row
        .onChildren()
        .filter(
          SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, ToggleableState.On)
        )
        .fetchSemanticsNodes()
        .isNotEmpty()
    }
    assertEquals(true, (FilterMode.TITLE to "another title" to true) in storedFilters())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aConfirmedDeletionRemovesTheFilter() {
    showFilters()
    deleteButton("sample title").performClick()
    composeRule.onNodeWithText("Delete").performClick()
    waitForText("sample title", shown = false)
    assertEquals(
      listOf("another title", "uploader", "female:example", "commenter"),
      storedFilters().map { it.first.second },
    )
  }
}
