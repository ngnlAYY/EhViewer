package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeUp
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.FAB_MAIN_TAG
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_TAG
import moe.tarsin.ehviewer.rust.ui.component.fabTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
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
import uniffi.ehviewer.DownloadsBody
import uniffi.ehviewer.DownloadsButton
import uniffi.ehviewer.DownloadsDialog
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsGroupKind
import uniffi.ehviewer.DownloadsGroupRow
import uniffi.ehviewer.DownloadsProgress
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.SuggestionSource

/** Behavior and interaction tests for [DownloadsScreen], cards, sheet, and dialogs. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class DownloadsScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()
  private var menus = 0

  private fun show(snapshot: DownloadsSnapshot? = fakeDownloadsSnapshot()): FakeDownloadsSurface {
    val surface = FakeDownloadsSurface(snapshot)
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
        DownloadsScreen(surface.view, surface.bar, labels, onMenu = { menus++ })
      }
    }
    return surface
  }

  @Test
  fun nullSnapshotShowsNothingAndRestoringAndEmptyStatesRender() {
    val surface = show(null)
    composeRule.onNodeWithTag(DOWNLOADS_LIST_TAG).assertDoesNotExist()

    composeRule.mainClock.autoAdvance = false
    surface.state.value = fakeDownloadsSnapshot(count = 0, body = DownloadsBody.Restoring)
    composeRule.mainClock.advanceTimeBy(100)
    composeRule.onNodeWithTag(DOWNLOADS_SPINNER_TAG).assertIsDisplayed()

    composeRule.mainClock.autoAdvance = true
    surface.state.value =
      fakeDownloadsSnapshot(count = 0, body = DownloadsBody.Empty("No downloads"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("No downloads").assertIsDisplayed()
  }

  @Test
  fun cardsRenderProgressStatesAndHandleTapsSelectionAndGridToggle() {
    val cards =
      listOf(
        fakeDownloadCard(0, progress = DownloadsProgress.Idle, button = DownloadsButton.START),
        fakeDownloadCard(1, progress = DownloadsProgress.Preparing, button = DownloadsButton.STOP),
        fakeDownloadCard(
          2,
          progress = DownloadsProgress.Running("3/10", "1.2 MiB/s", 0.3f),
          button = DownloadsButton.DONE,
          checked = true,
        ),
      )
    val surface = show(fakeDownloadsSnapshot().copy(cards = cards))
    composeRule.onNodeWithText("3/10").assertIsDisplayed()
    composeRule.onNodeWithText("1.2 MiB/s").assertIsDisplayed()
    composeRule.onNodeWithTag(downloadCheckTag(2)).assertIsDisplayed()

    composeRule.onNodeWithTag(downloadTag(0)).performClick()
    composeRule.onNodeWithTag(downloadTag(1)).performTouchInput { longClick() }
    composeRule.onNodeWithTag(downloadCoverTag(0)).performClick()
    composeRule.onNodeWithTag(downloadButtonTag(0)).performClick()
    composeRule.onNodeWithTag(downloadButtonTag(1)).performClick()
    composeRule.onNodeWithTag(downloadButtonTag(2)).performClick()
    assertTrue("tap:0" in surface.calls)
    assertTrue("long:1" in surface.calls)
    assertTrue("detail:0" in surface.calls)
    assertTrue("start:0" in surface.calls)
    assertTrue("stop:1" in surface.calls)
    assertTrue("start:2" in surface.calls)
    assertTrue("stop:2" !in surface.calls)

    surface.state.value = surface.state.value!!.copy(selecting = true)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(downloadCoverTag(0)).assertDoesNotExist()
    composeRule.onNodeWithTag(downloadButtonTag(0)).assertDoesNotExist()

    composeRule.onNodeWithTag(DOWNLOADS_GRID_TAG).performClick()
    assertTrue("toggle-grid" in surface.calls)
    surface.state.value = fakeDownloadsSnapshot(count = 4, grid = true)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(downloadTag(0)).performClick()
    composeRule.onNodeWithTag(downloadTag(1)).performTouchInput { longClick() }
    assertTrue("tap:0" in surface.calls)
    assertTrue("detail:1" in surface.calls)
  }

  @Test
  fun menuActionsAndSearchBarAndFabsWork() {
    val suggestions =
      listOf(
        SuggestionRow(SuggestionSource.HISTORY, "recent query", null),
        SuggestionRow(SuggestionSource.TAG, "artist:foo", "foo"),
      )
    val surface =
      show(
        fakeDownloadsSnapshot(
          count = 20,
          fabs = DownloadsFabAction.entries,
          fabsExpanded = true,
          suggestions = suggestions,
          notice = "Downloads started",
        )
      )
    composeRule.mainClock.advanceTimeBy(5_000)
    composeRule.waitForIdle()
    assertTrue("dismiss-notice" in surface.calls)

    DownloadsFabAction.entries.forEachIndexed { index, action ->
      composeRule.onNodeWithTag(fabTag(index)).performClick()
      assertEquals("fab:$action", surface.calls.last())
    }
    composeRule.onNodeWithTag(FAB_MAIN_TAG).performClick()
    assertEquals("fab-expanded:false", surface.calls.last())
    surface.state.value =
      surface.state.value!!.copy(fab = surface.state.value!!.fab.copy(expanded = false))
    composeRule.waitForIdle()

    for (index in 1..4) {
      composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
      composeRule.onNodeWithTag(downloadsMenuTag(index)).performClick()
    }
    assertTrue("start-all" in surface.calls)
    assertTrue("stop-all" in surface.calls)
    assertTrue("reset-progress" in surface.calls)
    assertTrue("start-all-reversed" in surface.calls)

    composeRule.onNodeWithTag(SEARCH_MENU_TAG).performClick()
    assertEquals(1, menus)

    composeRule.onNodeWithTag(DOWNLOADS_LIST_TAG).performTouchInput { swipeUp() }
    assertTrue("fab-hidden:true" in surface.calls)

    composeRule.onNodeWithTag(DOWNLOADS_LIST_TAG).performTouchInput {
      swipeDown()
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Downloads").performClick()
    assertTrue("search-expanded:true" in surface.calls)
    surface.state.value =
      surface.state.value!!.copy(bar = surface.state.value!!.bar.copy(expanded = true))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SEARCH_IMAGE_TAG).performClick()
    assertTrue("image-search" in surface.calls)
    composeRule.onNodeWithTag(suggestionTag(0)).performClick()
    composeRule.onNodeWithTag(suggestionDeleteTag(0)).performClick()
    assertTrue("suggestion:0" in surface.calls)
    assertTrue("delete-suggestion:0" in surface.calls)
    composeRule.onNode(hasSetTextAction()).performTextInput("touhou")
    composeRule.onNode(hasSetTextAction()).performImeAction()
    assertTrue("submit:touhou" in surface.calls)
  }

  @Test
  fun aChangedFilterBringsTheScrolledAwaySearchBarBack() {
    val surface = show(fakeDownloadsSnapshot(count = 20))
    composeRule.onNodeWithTag(DOWNLOADS_LIST_TAG).performTouchInput { swipeUp() }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).assertIsNotDisplayed()

    // An empty list cannot scroll the bar back, and emptying alone leaves it where it is.
    val emptied = fakeDownloadsSnapshot(count = 0)
    surface.state.value = emptied
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).assertIsNotDisplayed()

    surface.state.value = emptied.copy(searchBarResets = 1uL)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).assertIsDisplayed()
  }

  @Test
  fun groupSheetEditsReordersSwipesDeletesAndPicksGroups() {
    val surface = show()
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithTag(downloadsMenuTag(0)).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsDisplayed()

    composeRule.onNodeWithTag(LABEL_ADD_TAG).performClick()
    composeRule.onNodeWithTag(LABEL_DEFAULT_TAG).performClick()
    composeRule.onNodeWithTag(LABEL_GROUPING_TAG).performClick()
    assertTrue("new-label" in surface.calls)
    assertTrue("choose-default-label" in surface.calls)
    assertTrue("choose-grouping" in surface.calls)

    composeRule.onNodeWithTag(groupEditTag(2)).performClick()
    assertTrue("rename-label:Favs" in surface.calls)

    composeRule.onNodeWithTag(groupHandleTag(2)).performTouchInput {
      down(center)
      moveBy(Offset(0f, 120f))
      up()
    }
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("move-label:0:") })

    composeRule.onNodeWithTag(groupTag(2)).performTouchInput { swipeLeft() }
    composeRule.waitForIdle()
    assertTrue("delete-label:Favs" in surface.calls)

    composeRule.onNodeWithTag(groupTag(0)).performClick()
    composeRule.waitForIdle()
    assertTrue("show-all" in surface.calls)
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsNotDisplayed()

    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithTag(downloadsMenuTag(0)).performClick()
    composeRule.onNodeWithTag(groupTag(1)).performClick()
    composeRule.waitForIdle()
    assertTrue("show-ungrouped" in surface.calls)

    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithTag(downloadsMenuTag(0)).performClick()
    composeRule.onNodeWithTag(groupTag(2)).performClick()
    composeRule.waitForIdle()
    assertTrue("show-group:Favs" in surface.calls)

    val artistRows =
      listOf(
        DownloadsGroupRow(DownloadsGroupKind.ALL, "", "All (2)", true),
        DownloadsGroupRow(DownloadsGroupKind.UNGROUPED, "", "Unknown (1)", false),
        DownloadsGroupRow(DownloadsGroupKind.NAMED, "artist:a", "artist:a (1)", false),
      )
    surface.state.value = fakeDownloadsSnapshot(editable = false, sheetRows = artistRows)
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithTag(downloadsMenuTag(0)).performClick()
    composeRule.onNodeWithTag(LABEL_ADD_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(LABEL_DEFAULT_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(groupTag(2)).performClick()
    composeRule.waitForIdle()
    assertTrue("show-group:artist:a" in surface.calls)
  }

  @Test
  fun allDownloadsDialogsSendTheirAnswers() {
    val surface =
      show(
        fakeDownloadsSnapshot(
          dialog =
            DownloadsDialog.Sort(
              title = "Sort by",
              rows = listOf("Time", "Title"),
              selected = 0u,
              groupText = "Group by label",
              group = false,
            )
        )
      )
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("sort:1:false", surface.calls.last())
    composeRule.onNodeWithTag(SORT_GROUP_TAG).performClick()
    composeRule.onNodeWithTag(choiceTag(0)).performClick()
    assertEquals("sort:0:true", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(
        dialog = DownloadsDialog.State("State", listOf("All", "Downloading", "Failed"), 1u)
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(choiceTag(2)).performClick()
    assertEquals("state:2", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(
        dialog = DownloadsDialog.Grouping("Group by", listOf("Label", "Artist"))
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("grouping:1", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(dialog = DownloadsDialog.Move("Move to", listOf("Default", "Favs")))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("move-to:1", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(
        dialog = DownloadsDialog.DefaultLabel("Default label", listOf("Ask", "Default", "Favs"), 0u)
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(choiceTag(2)).performClick()
    assertEquals("default-label:2", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(
        dialog = DownloadsDialog.Remove("Remove", "Delete 2 downloads?", "Also delete files", false)
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(REMOVE_FILES_TAG).performClick()
    composeRule.onNodeWithTag(DOWNLOADS_CONFIRM_TAG).performClick()
    assertEquals("confirm-remove:true", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(
        dialog = DownloadsDialog.LabelName("Rename label", "Label name", "Favs", "Already exists")
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Already exists").assertIsDisplayed()
    composeRule.onNodeWithTag(LABEL_NAME_TAG).performTextReplacement("Archive")
    composeRule.onNodeWithTag(DOWNLOADS_CONFIRM_TAG).performClick()
    assertEquals("confirm-label:Archive", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(dialog = DownloadsDialog.DeleteLabel("Delete label Favs?", "Delete"))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_CONFIRM_TAG).performClick()
    assertEquals("confirm-delete-label", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(dialog = DownloadsDialog.ResetProgress("Reset all reading progress?"))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_CONFIRM_TAG).performClick()
    assertEquals("confirm-reset", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(dialog = DownloadsDialog.DeleteSearch("Delete search?", "Delete"))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DOWNLOADS_CONFIRM_TAG).performClick()
    assertEquals("search-delete:true", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("search-delete:false", surface.calls.last())
  }
}
