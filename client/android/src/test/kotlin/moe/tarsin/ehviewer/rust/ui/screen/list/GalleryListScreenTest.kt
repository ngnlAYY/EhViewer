package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.swipeUp
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.DATE_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.component.FAB_MAIN_TAG
import moe.tarsin.ehviewer.rust.ui.component.FAB_OUTSIDE_TAG
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_SCRIM_TAG
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_TAG
import moe.tarsin.ehviewer.rust.ui.component.fabTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.FILES_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.NOTE_FIELD_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MAX
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MIN
import moe.tarsin.ehviewer.rust.ui.component.gallery.REMEMBER_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.actionTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.THUMBNAIL_FAILED_TAG
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.snapshot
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
import uniffi.ehviewer.ChoiceRow
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListDialog
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.RowPatch
import uniffi.ehviewer.ToplistChoice
import uniffi.ehviewer.ToplistSheet

/** The site's first day, 2007-03-21, as its UTC midnight in milliseconds. */
private const val FIRST_DAY = 1_174_435_200_000L

/** The Android trim level of an application in the background, at which the cache empties. */
private const val TRIM_BACKGROUND = 40

/** 2020-06-20 as its UTC midnight in milliseconds. */
private const val JUNE_20_2020 = 1_592_611_200_000L

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class GalleryListScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val dark = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)
  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()
  private var menus = 0

  private fun show(
    snapshot: GalleryListSnapshot?,
    theme: uniffi.ehviewer.ThemeSnapshot = light,
  ): FakeSurface {
    val surface = FakeSurface(snapshot)
    show(surface, theme)
    return surface
  }

  private val search = FakeSearchSurface()

  private fun show(surface: FakeSurface, theme: uniffi.ehviewer.ThemeSnapshot = light) {
    composeRule.show(theme) {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
        GalleryListScreen(
          surface.view,
          search.view,
          search.bar,
          search.account,
          surface.actions,
          labels,
          onMenu = { menus++ },
        )
      }
    }
  }

  private val toplists =
    ToplistSheet(
      "Toplist",
      listOf(
        ToplistChoice("11", "All-time", false),
        ToplistChoice("12", "Past year", true),
        ToplistChoice("13", "Past month", false),
        ToplistChoice("15", "Yesterday", false),
      ),
    )

  private fun menu() =
    ActionSheet.Menu(
      "Gallery number 3",
      listOf(
        ActionRow(GalleryAction.READ, "Read"),
        ActionRow(GalleryAction.DOWNLOAD, "Download"),
        ActionRow(GalleryAction.DELETE_DOWNLOAD, "Delete download"),
        ActionRow(GalleryAction.UNFAVORITE, "Remove from favourites"),
        ActionRow(GalleryAction.FAVORITE, "Add to favourites"),
        ActionRow(GalleryAction.MOVE, "Move"),
      ),
    )

  @Test
  fun theDetailModeShowsTheGalleriesUnderTheSearchBarFrame() {
    show(fakeList())
    composeRule.onNodeWithText("Homepage").assertIsDisplayed()
    composeRule.capture("gallery_list", "list_detail")
  }

  @Test
  fun theDetailModeInTheDarkTheme() {
    show(fakeList(), dark)
    composeRule.capture("gallery_list", "list_detail_dark")
  }

  @Test
  fun theThumbnailModeShowsAStaggeredGrid() {
    images.sizes = fakeShapes(18)
    show(fakeList(count = 18, grid = true))
    composeRule.capture("gallery_list", "list_grid")
  }

  @Test
  fun aWideOrALongCoverShowsWholeOnItsCard() {
    images.sizes =
      mapOf(
        fakeKey(0).key to (60 to 40),
        fakeKey(1).key to (20 to 80),
        fakeKey(2).key to (60 to 60),
      )
    show(fakeList(count = 4))
    composeRule.capture("gallery_list", "list_cover_shapes")
  }

  private fun gridRatio(index: Int): Float {
    val size = composeRule.onNodeWithTag(galleryTag(index)).fetchSemanticsNode().size
    return size.width.toFloat() / size.height
  }

  @Test
  fun aGridCardTakesTheShapeOfItsPictureOnceItLoads() {
    val gate = CompletableDeferred<Unit>()
    images.gate = gate
    images.sizes = mapOf(fakeKey(0).key to (60 to 40), fakeKey(1).key to (20 to 80))
    val list = fakeList(count = 3, grid = true)
    show(list.copy(items = list.items.map { it.copy(thumbnailRatio = 0f) }))
    for (index in 0..2) assertEquals(DEFAULT_THUMB_RATIO, gridRatio(index), 0.01f)
    gate.complete(Unit)
    composeRule.waitForIdle()
    assertEquals(RATIO_MAX, gridRatio(0), 0.01f)
    assertEquals(RATIO_MIN, gridRatio(1), 0.01f)
    assertEquals(40f / 60, gridRatio(2), 0.01f)
  }

  @Test
  fun aGridCardThatComesBackKeepsTheShapeOfItsPicture() {
    images.sizes = mapOf(fakeKey(0).key to (60 to 40))
    val loader = ThumbnailLoader(images)
    val surface = FakeSurface(fakeList(count = 60, grid = true))
    composeRule.show(light) {
      CompositionLocalProvider(LocalThumbnailLoader provides loader) {
        GalleryListScreen(
          surface.view,
          search.view,
          search.bar,
          search.account,
          surface.actions,
          labels,
          onMenu = {},
        )
      }
    }
    composeRule.waitForIdle()
    assertEquals(RATIO_MAX, gridRatio(0), 0.01f)
    loader.trimMemory(TRIM_BACKGROUND)
    images.gate = CompletableDeferred()
    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(50)
    composeRule.onNodeWithTag(galleryTag(0)).assertDoesNotExist()
    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(0)
    assertEquals(RATIO_MAX, gridRatio(0), 0.01f)
  }

  @Test
  fun aThumbnailThatFailsShowsTheFailureIcon() {
    images.failing = setOf(fakeKey(0).key)
    show(fakeList(count = 3))
    composeRule.onNodeWithTag(THUMBNAIL_FAILED_TAG, useUnmergedTree = true).assertIsDisplayed()
    composeRule.capture("gallery_list", "list_thumbnail_failed")
  }

  @Test
  fun theMenuButtonOpensTheDrawer() {
    show(fakeList())
    composeRule.onNodeWithTag(MENU_BUTTON_TAG).performClick()
    assertEquals(1, menus)
  }

  @Test
  fun aTapOpensAndALongPressSelectsTheGallery() {
    val surface = show(fakeList())
    composeRule.onNodeWithTag(galleryTag(2)).performClick()
    composeRule.onNodeWithTag(galleryTag(1)).performTouchInput { longClick() }
    assertTrue("open:2" in surface.calls)
    assertTrue("long:1" in surface.calls)
  }

  @Test
  fun scrollingReportsTheShownGalleriesAndPrefetchesTheirNeighbours() {
    images.failing = emptySet()
    val surface = FakeSurface(fakeList(count = 60))
    surface.prefetched = listOf(fakeKey(59))
    show(surface)
    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(40)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") && it != "shown:0" })
    assertTrue(images.prefetches.any { fakeKey(59) in it })
  }

  @Test
  fun rowsLoadedAnewReportTheFirstAndTheLastShownGalleryAgain() = reportsTheEdges(grid = false)

  @Test fun rowsLoadedAnewReportTheirEdgesAgainInThumbnailMode() = reportsTheEdges(grid = true)

  private fun reportsTheEdges(grid: Boolean) {
    val rows = fakeList(count = 60, grid = grid)
    val surface = show(rows)
    composeRule.waitForIdle()
    val reported = surface.calls.filter { it.startsWith("shown:") }.takeLast(2)
    assertEquals("shown:0", reported.first())
    assertTrue(reported.last() != "shown:0")

    surface.calls.clear()
    surface.state.value = rows.copy(patch = RowPatch(1uL, 60u, null))
    composeRule.waitForIdle()
    assertEquals(reported, surface.calls.filter { it.startsWith("shown:") })
  }

  @Test
  fun scrollingTheThumbnailModeReportsTheShownGalleries() {
    val surface = FakeSurface(fakeList(count = 60, grid = true))
    show(surface)
    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(40)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") && it != "shown:0" })
  }

  @Test
  fun loadingFromEmptySpinnerFiresItemShownAndPrefetch() {
    images.failing = emptySet()
    val surface = FakeSurface(fakeList(count = 0, body = ListBody.Spinner))
    surface.prefetched = listOf(fakeKey(0))
    show(surface)
    composeRule.waitForIdle()
    assertTrue(surface.calls.none { it.startsWith("shown:") })
    surface.state.value = fakeList(count = 12, body = ListBody.Rows)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") })
    assertTrue(images.prefetches.any { fakeKey(0) in it })
  }

  @Test
  fun scrollingDownHidesTheButtonsAndUpShowsThem() {
    val surface = show(fakeList(count = 60))
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput { swipeUp() }
    assertTrue("hidden:true" in surface.calls)
    surface.state.value = surface.state.value!!.copy(fabsHidden = true)
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput { swipeDown() }
    assertTrue("hidden:false" in surface.calls)
  }

  @Test
  fun theButtonsOpenAndSendTheirActions() {
    val surface = show(fakeList())
    composeRule.onNodeWithTag(FAB_MAIN_TAG).performClick()
    assertEquals("expanded:true", surface.calls.last())
    surface.state.value = surface.state.value!!.copy(fabsExpanded = true)
    composeRule.waitForIdle()
    composeRule.capture("gallery_list", "list_buttons_open")
    composeRule.onNodeWithTag(fabTag(2)).performClick()
    assertEquals("fab:GO_TO", surface.calls.last())
    surface.state.value = surface.state.value!!.copy(fabsExpanded = false)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(FAB_MAIN_TAG).assertIsDisplayed()
  }

  @Test
  fun aTapOutsideClosesTheOpenButtons() {
    val surface = show(fakeList().copy(fabsExpanded = true))
    composeRule.onNodeWithTag(FAB_OUTSIDE_TAG).performTouchInput { click(topCenter) }
    composeRule.waitForIdle()
    assertEquals("expanded:false", surface.calls.last())
  }

  @Test
  fun backClosesTheOpenButtons() {
    val surface = show(fakeList().copy(fabsExpanded = true))
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("expanded:false", surface.calls.last())
  }

  @Test
  fun theButtonsOfEveryKindShowTheirIcons() {
    val surface = show(fakeList().copy(fabsExpanded = true, fabs = ListFab.entries))
    composeRule.onNodeWithTag(fabTag(3)).performClick()
    assertEquals("fab:LAST_PAGE", surface.calls.last())
    composeRule.onNodeWithTag(fabTag(0)).performClick()
    assertEquals("fab:SHUFFLE", surface.calls.last())
    composeRule.onNodeWithTag(fabTag(1)).performClick()
    assertEquals("fab:REFRESH", surface.calls.last())
  }

  @Test
  fun hiddenButtonsAreNotShown() {
    show(fakeList().copy(fabsHidden = true))
    composeRule.onNodeWithTag(FAB_MAIN_TAG).assertDoesNotExist()
  }

  @Test
  fun aListWithoutButtonsHasNoButtonLayout() {
    show(fakeList().copy(fabs = emptyList()))
    composeRule.onNodeWithTag(FAB_MAIN_TAG).assertDoesNotExist()
  }

  @Test
  fun aPullSendsTheRefresh() {
    val surface = show(fakeList())
    composeRule.onNodeWithTag(LIST_TAG).performTouchInput {
      swipeDown(startY = top + 10f, endY = bottom - 10f, durationMillis = 400)
    }
    composeRule.waitForIdle()
    assertTrue("pull" in surface.calls)
  }

  @Test
  fun aRefreshShowsTheIndicator() {
    composeRule.mainClock.autoAdvance = false
    show(fakeList().copy(refreshing = true))
    composeRule.mainClock.advanceTimeBy(600)
    composeRule.capture("gallery_list", "list_refreshing", settle = false)
  }

  @Test
  fun aLoadingListShowsTheSpinner() {
    composeRule.mainClock.autoAdvance = false
    show(fakeList(count = 0, body = ListBody.Spinner))
    composeRule.mainClock.advanceTimeBy(100)
    composeRule.onNodeWithTag(LIST_SPINNER_TAG).assertIsDisplayed()
  }

  @Test
  fun aFailedListShowsTheTipAndATapRetries() {
    val surface = show(fakeList(count = 0, body = ListBody.Failed("The site cannot be reached")))
    composeRule.onNodeWithText("The site cannot be reached").assertIsDisplayed()
    composeRule.capture("gallery_list", "list_failed")
    composeRule.onNodeWithTag(LIST_FAILURE_TAG).performClick()
    assertEquals("retry", surface.calls.last())
  }

  @Test
  fun anEmptyListShowsItsMessage() {
    show(fakeList(count = 0, body = ListBody.Empty("No hits")))
    composeRule.onNodeWithText("No hits").assertIsDisplayed()
    composeRule.capture("gallery_list", "list_empty")
  }

  @Test
  fun theFooterShowsTheNextPageLoadingOrItsFailure() {
    val surface = show(fakeList(count = 2, footer = ListFooter.Failed("Timed out", "Retry")))
    composeRule.onNodeWithText("Timed out").assertIsDisplayed()
    composeRule.onNodeWithText("Retry").performClick()
    assertEquals("retry", surface.calls.last())
    composeRule.mainClock.autoAdvance = false
    surface.state.value = surface.state.value!!.copy(footer = ListFooter.Loading)
    composeRule.mainClock.advanceTimeBy(100)
    composeRule.onNodeWithText("Timed out").assertDoesNotExist()
  }

  @Test
  fun theFooterOfTheThumbnailMode() {
    show(fakeList(count = 2, grid = true, footer = ListFooter.Failed("Timed out", "Retry")))
    composeRule.onNodeWithText("Timed out").assertIsDisplayed()
  }

  @Test
  fun aSnapshotThatLeftTheStackShowsNothing() {
    show(null)
    composeRule.onNodeWithText("Homepage").assertDoesNotExist()
  }

  @Test
  fun aScrollResetMovesTheListToItsTop() {
    val surface = show(fakeList(count = 60))
    composeRule.onNodeWithTag(LIST_TAG).performScrollToIndex(30)
    composeRule.onNodeWithTag(galleryTag(0)).assertDoesNotExist()
    surface.state.value = surface.state.value!!.copy(scrollResets = 1uL)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
  }

  @Test
  fun theToplistSheetOpensFromTheBarAndPicksAList() {
    val surface = show(fakeList().copy(title = "Toplist", toplists = toplists))
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(TOPLIST_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsDisplayed()
    composeRule.capture("gallery_list", "toplist_sheet")
    composeRule.onNodeWithTag(toplistTag("13")).performClick()
    assertEquals("toplist:13", surface.calls.last())
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
  }

  @Test
  fun theScrimClosesTheToplistSheet() {
    val surface = show(fakeList().copy(title = "Toplist", toplists = toplists))
    composeRule.onNodeWithTag(TOPLIST_BUTTON_TAG).performClick()
    composeRule.onNodeWithTag(SIDE_SHEET_SCRIM_TAG).performTouchInput { click(topLeft) }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
    assertTrue(surface.calls.none { it.startsWith("toplist:") })
  }

  @Test
  fun backAndADragTowardTheEndCloseTheToplistSheet() {
    val surface = show(fakeList().copy(title = "Toplist", toplists = toplists))
    composeRule.onNodeWithTag(TOPLIST_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.runOnUiThread { composeRule.activity.onBackPressedDispatcher.onBackPressed() }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()

    composeRule.onNodeWithTag(TOPLIST_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).performTouchInput {
      swipe(center, center + Offset(30f, 0f), durationMillis = 2000)
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).performTouchInput { swipeRight() }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertDoesNotExist()
    assertTrue(surface.calls.none { it.startsWith("toplist:") })
  }

  @Test
  fun aListWithoutToplistsHasNoSheetButton() {
    show(fakeList())
    composeRule.onNodeWithTag(TOPLIST_BUTTON_TAG).assertDoesNotExist()
  }

  @Test
  fun thePageDialogSendsTheInputAndShowsTheRejection() {
    val surface = show(fakeList().copy(dialog = ListDialog.Page("Go to page", "1 - 100", null)))
    composeRule.onNodeWithTag(PAGE_FIELD_TAG).performTextInput("42")
    composeRule.capture("gallery_list", "page_dialog")
    composeRule.onNodeWithText("OK").performClick()
    assertEquals("page:42", surface.calls.last())
    surface.state.value =
      surface.state.value!!.copy(dialog = ListDialog.Page("Go to page", "1 - 100", "Out of range"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Out of range").assertIsDisplayed()
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("cancel", surface.calls.last())
  }

  @Test
  fun theDateDialogOpensOnTheLastDayItOffersAndSendsTheDayThatWasPicked() {
    val date = ListDialog.Date("Jump to date", FIRST_DAY, JUNE_20_2020)
    val surface = show(fakeList().copy(dialog = date))
    composeRule.onNodeWithText("Jump to date").assertIsDisplayed()
    composeRule.onNodeWithTag(DATE_CONFIRM_TAG).performClick()
    assertEquals("cancel", surface.calls.last())
    composeRule.onNode(hasText("June 21, 2020", substring = true)).assertIsNotEnabled()
    composeRule
      .onNode(hasText("June 15, 2020", substring = true) and hasClickAction())
      .performClick()
    composeRule.onNodeWithTag(DATE_CONFIRM_TAG).performClick()
    assertEquals("date:2020-06-15", surface.calls.last())
    surface.state.value = surface.state.value!!.copy(dialog = date)
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals("cancel", surface.calls.last())
  }

  @Test
  fun theActionMenuListsTheActionsAndSendsThePick() {
    val surface = show(fakeList().copy(actions = ActionsSnapshot(menu(), null)))
    composeRule.onNodeWithText("Gallery number 3").assertIsDisplayed()
    composeRule.capture("gallery_list", "action_menu")
    for (action in GalleryAction.entries) {
      composeRule.onNodeWithTag(actionTag(action)).performClick()
      assertEquals("action:$action", surface.calls.last())
    }
  }

  @Test
  fun theDownloadLabelQuestionSendsTheRowAndTheMemory() {
    val surface =
      show(
        fakeList()
          .copy(
            actions =
              ActionsSnapshot(
                ActionSheet.DownloadLabel("Download to", listOf("Default", "Later"), "Remember"),
                null,
              )
          )
      )
    composeRule.capture("gallery_list", "download_label")
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("download-label:1:false", surface.calls.last())
    composeRule.onNodeWithTag(REMEMBER_TAG).performClick()
    composeRule.onNodeWithTag(choiceTag(0)).performClick()
    assertEquals("download-label:0:true", surface.calls.last())
  }

  @Test
  fun theMoveQuestionSendsTheRow() {
    val surface =
      show(
        fakeList()
          .copy(
            actions =
              ActionsSnapshot(ActionSheet.MoveLabel("Move to", listOf("Default", "Later")), null)
          )
      )
    composeRule.capture("gallery_list", "move_label")
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("move:1", surface.calls.last())
  }

  @Test
  fun theFavoriteQuestionSendsTheSlotWithTheNote() {
    val surface =
      show(
        fakeList()
          .copy(
            actions =
              ActionsSnapshot(
                ActionSheet.FavoriteSlot(
                  "Add to favourites",
                  listOf(ChoiceRow("Favorites 0", false), ChoiceRow("Favorites 1", true)),
                  false,
                  "Note",
                  "old",
                  5u,
                ),
                null,
              )
          )
      )
    composeRule.capture("gallery_list", "favorite_chooser")
    composeRule.onNodeWithTag(NOTE_FIELD_TAG).performTextInput("-new-long")
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("favorite-slot:1:old-new-long", surface.calls.last())
  }

  @Test
  fun theFavoriteCircleHoldsTheRemovalRowTheLocalRowAndTheCategories() {
    val rows =
      listOf(ChoiceRow("Remove from favourites", false), ChoiceRow("Local Favorites", false)) +
        (0..9).map { ChoiceRow("Shelf $it", it == 2) }
    val surface =
      show(
        fakeList()
          .copy(
            actions =
              ActionsSnapshot(
                ActionSheet.FavoriteSlot(
                  "Add to favorites",
                  rows,
                  true,
                  "Favorite Note",
                  "Saved note",
                  200u,
                ),
                null,
              )
          )
      )
    composeRule.onNodeWithText("Saved note").assertIsDisplayed()
    composeRule.capture("gallery_list", "favorite_circle")
    composeRule.onNodeWithTag(choiceTag(0)).performClick()
    assertEquals("favorite-slot:0:Saved note", surface.calls.last())
  }

  @Test
  fun theRemovalQuestionSendsTheFilesChoice() {
    val surface =
      show(
        fakeList()
          .copy(
            actions =
              ActionsSnapshot(
                ActionSheet.ConfirmRemove("Remove", "Delete it?", "Delete files", false),
                null,
              )
          )
      )
    composeRule.onNodeWithText("Delete it?").assertIsDisplayed()
    composeRule.capture("gallery_list", "remove_download")
    composeRule.onNodeWithText("OK").performClick()
    assertEquals("remove:false", surface.calls.last())
    composeRule.onNodeWithTag(FILES_TAG).performClick()
    composeRule.onNodeWithText("OK").performClick()
    assertEquals("remove:true", surface.calls.last())
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals("dismiss-sheet", surface.calls.last())
  }

  @Test
  fun aNoticeShowsInASnackbarAndIsAcknowledged() {
    val surface = show(fakeList().copy(actions = ActionsSnapshot(null, "Added to favourites")))
    composeRule.onNodeWithText("Added to favourites").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(5_000)
    assertTrue("dismiss-notice" in surface.calls)
  }
}
