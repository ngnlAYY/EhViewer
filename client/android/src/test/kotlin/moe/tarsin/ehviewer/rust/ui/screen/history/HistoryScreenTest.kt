package moe.tarsin.ehviewer.rust.ui.screen.history

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.actionTag
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_MENU_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionDeleteTag
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.ActionRow
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.HistoryDialog
import uniffi.ehviewer.HistorySnapshot
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.SuggestionSource

/** Behavior and interaction tests for [HistoryScreen]. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class HistoryScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()
  private var menus = 0

  private fun show(snapshot: HistorySnapshot? = fakeHistorySnapshot()): FakeHistorySurface {
    val surface = FakeHistorySurface(snapshot)
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
        HistoryScreen(surface.view, surface.bar, surface.actions, labels, onMenu = { menus++ })
      }
    }
    return surface
  }

  @Test
  fun nullSpinnerFailedEmptyAndFooterStatesRender() {
    val surface = show(null)
    composeRule.onNodeWithTag(LIST_TAG).assertDoesNotExist()

    surface.state.value = fakeHistorySnapshot(count = 0, body = HistoryBody.Spinner)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(LIST_TAG).assertExists()

    surface.state.value = fakeHistorySnapshot(count = 0, body = HistoryBody.Failed("Read failed"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Read failed").assertIsDisplayed()
    composeRule.onNodeWithTag(LIST_FAILURE_TAG).performClick()
    assertEquals("retry", surface.calls.last())

    surface.state.value = fakeHistorySnapshot(count = 0, body = HistoryBody.Empty("No history"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("No history").assertIsDisplayed()

    composeRule.mainClock.autoAdvance = false
    surface.state.value = fakeHistorySnapshot(count = 3, loadingMore = true, animateItems = false)
    composeRule.mainClock.advanceTimeBy(100)
    composeRule.onNodeWithTag(HISTORY_FOOTER_TAG).assertIsDisplayed()
  }

  @Test
  fun itemsTapLongPressSwipeDismissAndSearchWork() {
    val suggestions = listOf(SuggestionRow(SuggestionSource.HISTORY, "comic", null))
    val surface =
      show(
        fakeHistorySnapshot(
          count = 20,
          suggestions = suggestions,
          notice = "Removed from history",
          actions =
            ActionsSnapshot(
              ActionSheet.Menu(
                "Gallery 0",
                listOf(ActionRow(GalleryAction.READ, "Read")),
              ),
              "Action notice",
            ),
        )
      )
    composeRule.mainClock.advanceTimeBy(5_000)
    composeRule.waitForIdle()
    assertTrue("dismiss-notice" in surface.calls)
    assertTrue("dismiss-sheet-notice" in surface.calls)

    composeRule.onNodeWithTag(actionTag(GalleryAction.READ)).performClick()
    assertTrue("action:READ" in surface.calls)
    surface.state.value = surface.state.value!!.copy(actions = ActionsSnapshot(null, null))
    composeRule.waitForIdle()

    composeRule.onNodeWithTag(historyTag(0)).performClick()
    composeRule.onNodeWithTag(historyTag(1)).performTouchInput { longClick() }
    composeRule.onNodeWithTag(historyTag(2)).performTouchInput { swipeLeft() }
    composeRule.waitForIdle()
    assertTrue("open:0" in surface.calls)
    assertTrue("long:1" in surface.calls)
    assertTrue("dismiss:2" in surface.calls)

    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(15)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") && it != "shown:0" })

    composeRule.onNodeWithTag(SEARCH_MENU_TAG).performClick()
    assertEquals(1, menus)

    composeRule.onNodeWithTag(HISTORY_CLEAR_TAG).performClick()
    assertTrue("clear" in surface.calls)

    composeRule.onNodeWithText("History").performClick()
    assertTrue("expanded:true" in surface.calls)
    surface.state.value =
      surface.state.value!!.copy(bar = surface.state.value!!.bar.copy(expanded = true))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SEARCH_IMAGE_TAG).performClick()
    assertTrue("image-search" in surface.calls)
    composeRule.onNodeWithTag(suggestionTag(0)).performClick()
    composeRule.onNodeWithTag(suggestionDeleteTag(0)).performClick()
    assertTrue("suggestion:0" in surface.calls)
    assertTrue("delete-suggestion:0" in surface.calls)
    composeRule.onNode(hasSetTextAction()).performTextInput("manga")
    composeRule.onNode(hasSetTextAction()).performImeAction()
    assertTrue("submit:manga" in surface.calls)
  }

  @Test
  fun clearAndDeleteSearchDialogsAnswerConfirmedAndDismissed() {
    val surface =
      show(fakeHistorySnapshot(dialog = HistoryDialog.ConfirmClear("Clear all history?", "Clear")))
    composeRule.onNodeWithText("Clear all history?").assertIsDisplayed()
    composeRule.onNodeWithTag(HISTORY_CONFIRM_TAG).performClick()
    assertEquals("answer-clear:true", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("answer-clear:false", surface.calls.last())

    surface.state.value =
      fakeHistorySnapshot(dialog = HistoryDialog.DeleteSearch("Delete recorded search?", "Delete"))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(HISTORY_CONFIRM_TAG).performClick()
    assertEquals("search-delete:true", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("search-delete:false", surface.calls.last())
  }
}
