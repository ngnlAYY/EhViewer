package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_SCRIM_TAG
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_CLEAR_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.dropdownItemTag
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionDeleteTag
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.QuickChoice
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.SuggestionSource

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ListSearchTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()
  private val haptics = mutableListOf<HapticFeedbackType>()
  private val recorder =
    object : HapticFeedback {
      override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
        haptics += hapticFeedbackType
      }
    }

  private fun show(
    search: FakeSearchSurface,
    list: FakeSurface = FakeSurface(fakeList(count = 40)),
  ): FakeSurface {
    composeRule.show(light) {
      CompositionLocalProvider(
        LocalThumbnailLoader provides ThumbnailLoader(images),
        LocalHapticFeedback provides recorder,
      ) {
        GalleryListScreen(
          list.view,
          search.view,
          search.bar,
          search.account,
          list.actions,
          labels,
          onMenu = {},
        )
      }
    }
    return list
  }

  private val recent =
    listOf(
      SuggestionRow(SuggestionSource.HISTORY, "alpine", null),
      SuggestionRow(SuggestionSource.HISTORY, "beta", null),
      SuggestionRow(SuggestionSource.TAG, "female:alpha", "female: alpha tag"),
      SuggestionRow(SuggestionSource.OPEN_GALLERY, "Open the gallery", null),
    )

  private val quick =
    listOf(QuickChoice(1, "Alpha"), QuickChoice(2, "Beta"), QuickChoice(3, "Gamma"))

  @Test
  fun theCollapsedBarShowsTheListsTitleAndItsTrailingIcons() {
    show(FakeSearchSurface())
    composeRule.onNodeWithText("Homepage").assertIsDisplayed()
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(ACCOUNT_BUTTON_TAG).assertIsDisplayed()
  }

  @Test
  fun aListWithoutTitleShowsTheHint() {
    val list = FakeSurface(fakeList().copy(title = ""))
    show(FakeSearchSurface(), list)
    composeRule.onNodeWithText("Search").assertIsDisplayed()
  }

  @Test
  fun theBarLeavesWhileTheListScrollsDownAndReturnsWhileItScrollsUp() {
    show(FakeSearchSurface())
    val top = composeRule.onNodeWithTag(MENU_BUTTON_TAG).getUnclippedBoundsInRoot().top
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput { swipeUp() }
    composeRule.waitForIdle()
    val away = composeRule.onNodeWithTag(MENU_BUTTON_TAG).getUnclippedBoundsInRoot().top
    assertTrue(away < top - 40.dp, "the bar left: $away from $top")
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput { swipeDown() }
    composeRule.waitForIdle()
    val back = composeRule.onNodeWithTag(MENU_BUTTON_TAG).getUnclippedBoundsInRoot().top
    assertTrue(back > away, "the bar returned: $back from $away")
  }

  @Test
  fun aReloadBringsTheBarBack() {
    val list = show(FakeSearchSurface())
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput { swipeUp() }
    composeRule.waitForIdle()
    val away = composeRule.onNodeWithTag(MENU_BUTTON_TAG).getUnclippedBoundsInRoot().top
    list.state.value = list.state.value!!.copy(refreshing = true)
    composeRule.waitForIdle()
    assertTrue(composeRule.onNodeWithTag(MENU_BUTTON_TAG).getUnclippedBoundsInRoot().top > away)
  }

  @Test
  fun theExpandedBarListsTheSuggestionsAndSendsTheirInputs() {
    val search = FakeSearchSurface(fakeSearch(expanded = true, suggestions = recent))
    show(search)
    composeRule.onNodeWithText("Search").assertIsDisplayed()
    composeRule.onNodeWithTag(suggestionTag(2)).assertIsDisplayed()
    composeRule.onNodeWithText("female: alpha tag").assertIsDisplayed()
    composeRule.capture("search_bar", "expanded_recent")
    composeRule.onNodeWithTag(suggestionTag(1)).performClick()
    composeRule.onNodeWithTag(suggestionDeleteTag(0)).performClick()
    composeRule.onNodeWithTag(SEARCH_IMAGE_TAG).performClick()
    assertEquals(listOf("suggestion:1", "delete-suggestion:0", "image-search"), search.calls)
  }

  @Test
  fun theExpandedBarsBackButtonCollapsesIt() {
    val search = FakeSearchSurface(fakeSearch(expanded = true))
    show(search)
    composeRule.onNodeWithTag(MENU_BUTTON_TAG).performClick()
    assertEquals("expanded:false", search.calls.last())
  }

  @Test
  fun typingGoesToTheSearchAndTheKeyboardSubmitsTheText() {
    val search = FakeSearchSurface(fakeSearch(expanded = true))
    show(search)
    composeRule.onNode(hasSetTextAction()).performTextInput("abc")
    composeRule.waitForIdle()
    assertTrue("text:abc" in search.calls)
    composeRule.onNode(hasSetTextAction()).performImeAction()
    assertEquals("submit:abc", search.calls.last())
    composeRule.onNodeWithTag(SEARCH_CLEAR_TAG).performClick()
    composeRule.waitForIdle()
    assertEquals("text:", search.calls.last())
  }

  @Test
  fun aTextRustSetsReplacesTheFieldAndOneTheUserTypedIsKept() {
    val search = FakeSearchSurface(fakeSearch(expanded = true))
    show(search)
    search.state.value = fakeSearch(expanded = true, text = "female:\"alpha\$\"")
    composeRule.waitForIdle()
    composeRule.onNodeWithText("female:\"alpha\$\"").assertIsDisplayed()
    composeRule.onNodeWithTag(SEARCH_CLEAR_TAG).assertIsDisplayed()
    val calls = search.calls.size
    composeRule.onNode(hasSetTextAction()).performTextInput("x")
    composeRule.waitForIdle()
    search.state.value = fakeSearch(expanded = true, text = "female:\"alpha\$\"x")
    composeRule.waitForIdle()
    assertEquals(
      listOf("text:female:\"alpha\$\"x"),
      search.calls.drop(calls).filter { it.startsWith("text:") },
    )
  }

  @Test
  fun theFilterSendsItsInputs() {
    val search = FakeSearchSurface(fakeSearch(expanded = true, selected = setOf(2, 4)))
    show(search)
    composeRule.capture("search_bar", "expanded_filter")
    composeRule.onNodeWithTag(categoryChipTag(2)).performClick()
    composeRule.onNodeWithTag(LANGUAGE_CHIP_TAG).performClick()
    composeRule.onNodeWithTag(dropdownItemTag(LANGUAGE_CHIP_TAG, 2)).performClick()
    composeRule.onNodeWithTag(RATING_CHIP_TAG).performClick()
    composeRule.onNodeWithTag(dropdownItemTag(RATING_CHIP_TAG, 1)).performClick()
    composeRule.onNodeWithTag(PAGES_CHIP_TAG).performClick()
    composeRule
      .onNodeWithTag(advancedChipTag(AdvancedOption.ONLY_WITH_TORRENTS))
      .performScrollTo()
      .performClick()
    assertEquals(
      listOf(
        "category:2",
        "language:1",
        "rating:1",
        "page-range",
        "advanced:ONLY_WITH_TORRENTS",
      ),
      search.calls,
    )
  }

  @Test
  fun aPickedFilterShowsItsChoiceAndAnyShowsTheLabel() {
    val search = FakeSearchSurface(fakeSearch(expanded = true, pages = "10 - 200 P"))
    show(search)
    composeRule.onNodeWithText("10 - 200 P").assertIsDisplayed()
    composeRule.onNodeWithText("Language").assertIsDisplayed()
    val moved = fakeSearch(expanded = true)
    search.state.value =
      moved.copy(
        filter =
          moved.filter.copy(
            languages = moved.filter.languages.copy(selected = 2u),
            ratings = moved.filter.ratings.copy(selected = 9u),
          )
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("chinese").assertIsDisplayed()
    composeRule.onNodeWithText("Minimum Rating").assertIsDisplayed()
  }

  @Test
  fun theQuickSearchSheetOpensFromTheBarAndOpensASearch() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsDisplayed()
    assertTrue("quick-shown" in search.calls)
    composeRule.capture("search_bar", "quick_searches")
    composeRule.onNodeWithTag(quickTag(1)).performClick()
    assertEquals("quick-tapped:1", search.calls.last())
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
  }

  @Test
  fun theSheetsButtonsAskForHelpAndAddTheListAtItsFirstGallery() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(QUICK_HELP_TAG).performClick()
    composeRule.onNodeWithTag(QUICK_ADD_TAG).performClick()
    assertEquals("quick-add:0", search.calls.last())
    assertTrue("quick-help" in search.calls)
    composeRule.onNodeWithTag(SIDE_SHEET_SCRIM_TAG).performTouchInput { click(topLeft) }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
  }

  @Test
  fun theSheetsAddButtonIsOffWhileTheListLoads() {
    val base = fakeSearch(quick = emptyList(), quickTip = true)
    val search = FakeSearchSurface(base.copy(quick = base.quick.copy(addEnabled = false)))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(QUICK_TIP_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(QUICK_ADD_TAG).assertIsNotEnabled()
  }

  @Test
  fun aGridListAddsAtItsFirstGallery() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search, FakeSurface(fakeList(count = 20, grid = true)))
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(QUICK_ADD_TAG).performClick()
    assertEquals("quick-add:0", search.calls.last())
  }

  @Test
  fun aSwipeToTheStartAsksToDeleteAndADragReorders() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(quickTag(1)).performTouchInput { swipeLeft() }
    composeRule.waitForIdle()
    assertEquals("quick-swiped:1", search.calls.last())
  }

  @Test
  fun aDragOfTheHandleMovesTheRowBySteps() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(quickHandleTag(0), useUnmergedTree = true).performTouchInput {
      down(center)
      moveBy(Offset(0f, 8f))
      moveBy(Offset(0f, 200f))
      up()
    }
    composeRule.waitForIdle()
    assertEquals("quick-moved:0:2", search.calls.last())
    assertEquals(HapticFeedbackType.GestureThresholdActivate, haptics.first())
    assertTrue(HapticFeedbackType.SegmentFrequentTick in haptics)
    assertEquals(HapticFeedbackType.GestureEnd, haptics.last())
  }

  @Test
  fun aDragPassesRowsByTheirOwnHeights() {
    val long = "A search whose name is far too long for a single line of the sheet"
    // The names on two lines are the first and the last row laid out.
    val rows = listOf(long, "One", "Two", "Three", "Four", long)
    val choices = rows.mapIndexed { id, name -> QuickChoice(id + 1L, name) }
    val search = FakeSearchSurface(fakeSearch(quick = choices))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    val heights =
      rows.indices.map { row ->
        val bounds = composeRule.onNodeWithTag(quickTag(row)).getUnclippedBoundsInRoot()
        with(composeRule.density) { bounds.height.toPx() }
      }
    assertTrue(heights[0] > heights[1] && heights[5] > heights[1], "heights $heights")
    fun drag(row: Int, distance: Float) {
      composeRule.onNodeWithTag(quickHandleTag(row), useUnmergedTree = true).performTouchInput {
        down(center)
        moveBy(Offset(0f, distance))
        up()
      }
      composeRule.waitForIdle()
    }
    drag(1, heights[2] + heights[3] + heights[4])
    assertEquals("quick-moved:1:4", search.calls.last())
    drag(3, -(heights[0] + heights[1] + heights[2]))
    assertEquals("quick-moved:3:0", search.calls.last())
  }

  @Test
  fun aDragThatEndsWhereItStartedMovesNothing() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(quickHandleTag(2), useUnmergedTree = true).performTouchInput {
      down(center)
      moveBy(Offset(0f, 8f))
      moveBy(Offset(0f, -300f))
      cancel()
    }
    composeRule.onNodeWithTag(quickHandleTag(1), useUnmergedTree = true).performTouchInput {
      down(center)
      moveBy(Offset(0f, 8f))
      moveBy(Offset(0f, -8f))
      up()
    }
    composeRule.waitForIdle()
    assertTrue(search.calls.none { it.startsWith("quick-moved") })
  }

  @Test
  fun aSnapshotThatLeftTheStackHasNoSearchParts() {
    show(FakeSearchSurface(null))
    composeRule.onNodeWithText("Homepage").assertIsDisplayed()
    composeRule.onNodeWithTag(ACCOUNT_BUTTON_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).assertIsDisplayed()
  }

  @Test
  fun clearingATextRustEchoedIsSentToIt() {
    val search = FakeSearchSurface(fakeSearch(expanded = true))
    show(search)
    composeRule.onNode(hasSetTextAction()).performTextInput("abc")
    composeRule.waitForIdle()
    search.state.value = fakeSearch(expanded = true, text = "abc")
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SEARCH_CLEAR_TAG).performClick()
    composeRule.waitForIdle()
    assertEquals("text:", search.calls.last())
  }

  @Test
  fun aRowHeldAtTheEdgeOfALongSheetScrollsItAndDropsFurtherDown() {
    val many = List(60) { QuickChoice(it.toLong() + 1, "Search $it") }
    val search = FakeSearchSurface(fakeSearch(quick = many))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    val handle = composeRule.onNodeWithTag(quickHandleTag(0), useUnmergedTree = true)
    val bottom = composeRule.onNodeWithTag(SIDE_SHEET_TAG).getUnclippedBoundsInRoot().bottom
    val distance =
      with(composeRule.density) {
        (bottom - handle.getUnclippedBoundsInRoot().bottom).toPx()
      }
    handle.performTouchInput {
      down(center)
      moveBy(Offset(0f, 30f))
      moveBy(Offset(0f, distance))
    }
    composeRule.mainClock.advanceTimeBy(10_000)
    composeRule.waitForIdle()
    // The row stays under the finger, although its place in the list scrolled out of view.
    handle.assertIsDisplayed()
    val under = handle.getUnclippedBoundsInRoot().bottom
    assertTrue(under > bottom - 56.dp && under < bottom + 56.dp, "row at $under of $bottom")
    // The handle is the node the gesture started on; it stays while its row is dragged.
    handle.performTouchInput { up() }
    composeRule.waitForIdle()
    assertEquals("quick-moved:0:59", search.calls.last())
  }

  @Test
  fun aDraggedRowIsDrawnOverTheRowsItPasses() {
    val search = FakeSearchSurface(fakeSearch(quick = quick))
    show(search)
    composeRule.onNodeWithTag(QUICK_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    val handle = composeRule.onNodeWithTag(quickHandleTag(0), useUnmergedTree = true)
    handle.performTouchInput {
      down(center)
      moveBy(Offset(0f, 30f))
      moveBy(Offset(0f, 60f))
    }
    composeRule.capture("search_bar", "quick_dragged")
    handle.performTouchInput { up() }
  }
}
