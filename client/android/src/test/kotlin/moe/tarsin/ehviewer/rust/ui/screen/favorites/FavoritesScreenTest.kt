package moe.tarsin.ehviewer.rust.ui.screen.favorites

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.swipeUp
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.DATE_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.component.FAB_MAIN_TAG
import moe.tarsin.ehviewer.rust.ui.component.SIDE_SHEET_TAG
import moe.tarsin.ehviewer.rust.ui.component.fabTag
import moe.tarsin.ehviewer.rust.ui.component.gallery.REMEMBER_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionDeleteTag
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.list.ACCOUNT_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.MENU_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.RESET_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.SIGN_IN_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeKey
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeShapes
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.AccountDialog
import uniffi.ehviewer.AccountSnapshot
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.FavoritesDialog
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.LimitsBody
import uniffi.ehviewer.LimitsSummary
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.ResetButton
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.SuggestionSource

/** The site's first day, 2007-03-21, as its UTC midnight in milliseconds. */
private const val FIRST_DAY = 1_174_435_200_000L

/** 2020-06-20 as its UTC midnight in milliseconds. */
private const val JUNE_20_2020 = 1_592_611_200_000L

/** Behavior and interaction tests for [FavoritesScreen] over a fake favorites screen. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class FavoritesScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()
  private var menus = 0

  private fun show(snapshot: FavoritesSnapshot? = fakeFavoritesSnapshot()): FakeFavoritesSurface {
    val surface = FakeFavoritesSurface(snapshot)
    show(surface)
    return surface
  }

  private fun show(surface: FakeFavoritesSurface) {
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
        FavoritesScreen(
          surface.view,
          surface.bar,
          surface.account,
          surface.actions,
          labels,
          onMenu = { menus++ },
        )
      }
    }
  }

  @Test
  fun nullSpinnerFailedAndEmptyStatesRenderAndRetry() {
    val surface = show(null)
    composeRule.onNodeWithTag(FAVORITES_LIST_TAG).assertDoesNotExist()

    composeRule.mainClock.autoAdvance = false
    surface.state.value = fakeFavoritesSnapshot(count = 0, body = ListBody.Spinner)
    composeRule.mainClock.advanceTimeBy(100)
    composeRule.onNodeWithTag(FAVORITES_SPINNER_TAG).assertIsDisplayed()

    composeRule.mainClock.autoAdvance = true
    surface.state.value = fakeFavoritesSnapshot(count = 0, body = ListBody.Failed("Network error"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Network error").assertIsDisplayed()
    composeRule.onNodeWithTag(FAVORITES_FAILURE_TAG).performClick()
    assertEquals("retry", surface.calls.last())

    surface.state.value = fakeFavoritesSnapshot(count = 0, body = ListBody.Empty("No favorites"))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("No favorites").assertIsDisplayed()
  }

  @Test
  fun loadingFromEmptySpinnerFiresItemShownAndPrefetchInListAndGrid() {
    val surface = FakeFavoritesSurface(fakeFavoritesSnapshot(count = 0, body = ListBody.Spinner))
    surface.prefetched = listOf(fakeKey(0))
    show(surface)
    composeRule.waitForIdle()
    assertTrue(surface.calls.none { it.startsWith("shown:") })

    surface.state.value = fakeFavoritesSnapshot(count = 12, body = ListBody.Rows)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") })
    assertTrue(images.prefetches.any { fakeKey(0) in it })

    surface.calls.clear()
    images.prefetches.clear()
    surface.state.value = fakeFavoritesSnapshot(count = 0, grid = true, body = ListBody.Spinner)
    composeRule.waitForIdle()
    surface.state.value = fakeFavoritesSnapshot(count = 12, grid = true, body = ListBody.Rows)
    composeRule.waitForIdle()
    assertTrue(surface.calls.any { it.startsWith("shown:") })
    assertTrue(images.prefetches.any { fakeKey(0) in it })
  }

  @Test
  fun listAndGridItemsSelectionFootersPullAndScrollResetWork() {
    val items = listOf(fakeFavoriteItem(0, checked = true), fakeFavoriteItem(1, checked = false))
    val surface =
      show(
        fakeFavoritesSnapshot(
            count = 2,
            footer = ListFooter.Failed("Timed out", "Retry"),
            selecting = true,
          )
          .copy(items = items)
      )
    composeRule.onNodeWithTag(FAVORITE_CHECK_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(favoriteTag(0)).performClick()
    composeRule.onNodeWithTag(favoriteTag(1)).performTouchInput { longClick() }
    composeRule.onNodeWithText("Retry").performClick()
    assertTrue("tap:0" in surface.calls)
    assertTrue("long:1" in surface.calls)
    assertTrue("retry" in surface.calls)

    val many =
      fakeFavoritesSnapshot(
          count = 40,
          grid = true,
          footer = ListFooter.Failed("Timed out", "Retry"),
        )
        .copy(
          layout =
            uniffi.ehviewer.ListLayout(
              grid = true,
              thumbColumns = 3u,
              wideColumns = false,
              thumbSize = 40u,
            )
        )
    images.sizes = fakeShapes(many.items.size)
    surface.state.value = many
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(favoriteTag(0)).performClick()
    composeRule.onNodeWithTag(favoriteTag(1)).performTouchInput { longClick() }
    composeRule.onNodeWithTag(FAVORITES_LIST_TAG).performScrollToIndex(39)
    composeRule.onNodeWithText("Retry").performClick()
    assertTrue("tap:0" in surface.calls)
    assertTrue("long:1" in surface.calls)

    surface.state.value = many.copy(scrollResets = 1uL)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(favoriteTag(0)).assertIsDisplayed()
    composeRule.onNodeWithTag(FAVORITES_LIST_TAG).performTouchInput {
      swipeDown(startY = top + 10f, endY = bottom - 10f, durationMillis = 400)
    }
    composeRule.waitForIdle()
    assertTrue("pull" in surface.calls)
  }

  @Test
  fun categorySheetSearchBarFabsNoticesAndAccountDialogsWork() {
    val suggestions = listOf(SuggestionRow(SuggestionSource.HISTORY, "fav tag", null))
    val account =
      AccountSnapshot(
        signedIn = true,
        avatar = null,
        dialog =
          AccountDialog.Limits(
            "Image Limits",
            LimitsBody.Loaded(
              meter = 0.25f,
              summary = LimitsSummary.Count("Used: ", 10, 500),
              fundsText = "Funds",
              gp = 100,
              credit = 200,
              reset = ResetButton("Reset", "Reset limits"),
              refreshing = false,
            ),
          ),
        notice = "Account notice",
      )
    val surface =
      show(
        fakeFavoritesSnapshot(
          count = 20,
          fabs = FavoritesFab.entries,
          fabsExpanded = true,
          suggestions = suggestions,
          notice = "Fav notice",
          actions =
            ActionsSnapshot(
              ActionSheet.DownloadLabel("Download to", listOf("Default", "Later"), "Remember"),
              "Action notice",
            ),
          account = account,
        )
      )
    composeRule.mainClock.advanceTimeBy(15_000)
    composeRule.waitForIdle()
    assertTrue("dismiss-notice" in surface.calls)
    assertTrue("dismiss-sheet-notice" in surface.calls)
    assertTrue("dismiss-account-notice" in surface.calls)

    composeRule.onNodeWithTag(RESET_BUTTON_TAG).performClick()
    assertTrue("reset-limits" in surface.calls)
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertTrue("dismiss-account-dialog" in surface.calls)

    composeRule.onNodeWithTag(REMEMBER_TAG).performClick()
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertTrue("download-label:1:true" in surface.calls)

    surface.state.value =
      surface.state.value!!.copy(
        actions = ActionsSnapshot(null, null),
        account =
          AccountSnapshot(false, null, AccountDialog.SignIn("Please sign in", "Sign in"), null),
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIGN_IN_BUTTON_TAG).performClick()
    assertTrue("sign-in" in surface.calls)

    FavoritesFab.entries.forEachIndexed { index, fab ->
      composeRule.onNodeWithTag(fabTag(index)).performClick()
      assertEquals("fab:$fab", surface.calls.last())
    }
    composeRule.onNodeWithTag(FAB_MAIN_TAG).performClick()
    assertEquals("fabs-expanded:false", surface.calls.last())
    surface.state.value = surface.state.value!!.copy(fabsExpanded = false)
    composeRule.waitForIdle()

    surface.state.value =
      surface.state.value!!.copy(account = AccountSnapshot(false, null, null, null))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(ACCOUNT_BUTTON_TAG).performClick()
    assertTrue("account" in surface.calls)

    composeRule.onNodeWithTag(MENU_BUTTON_TAG).performClick()
    assertEquals(1, menus)

    composeRule.onNodeWithTag(FAVORITES_LIST_TAG).performTouchInput { swipeUp() }
    assertTrue("fabs-hidden:true" in surface.calls)

    composeRule.onNodeWithTag(FAVORITES_LIST_TAG).performTouchInput {
      swipeDown()
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(FAVORITES_SHEET_BUTTON_TAG).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).assertIsDisplayed()
    assertTrue("sheet-opened" in surface.calls)
    composeRule.onNodeWithTag(favoritesCategoryTag(0)).performClick()
    composeRule.waitForIdle()
    assertTrue("category:0" in surface.calls)

    composeRule.onNodeWithText("Favorites").performClick()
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
    composeRule.onNode(hasSetTextAction()).performTextInput("azur")
    composeRule.onNode(hasSetTextAction()).performImeAction()
    assertTrue("submit:azur" in surface.calls)
  }

  @Test
  fun allFavoritesDialogsSendTheirAnswers() {
    val surface =
      show(
        fakeFavoritesSnapshot(
          dialog = FavoritesDialog.Date("Jump to date", FIRST_DAY, JUNE_20_2020)
        )
      )
    composeRule
      .onNode(hasText("June 15, 2020", substring = true) and hasClickAction())
      .performClick()
    composeRule.onNodeWithTag(DATE_CONFIRM_TAG).performClick()
    assertEquals("date:2020-06-15", surface.calls.last())

    surface.state.value =
      fakeFavoritesSnapshot(dialog = FavoritesDialog.ConfirmDelete("Delete", "Remove 2 favorites?"))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(FAVORITES_DELETE_CONFIRM_TAG).performClick()
    assertEquals("confirm-delete", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("cancel-dialog", surface.calls.last())

    surface.state.value =
      fakeFavoritesSnapshot(
        dialog = FavoritesDialog.Move("Move to", listOf("Local Favorites", "Favorites 0"))
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("move-to:1", surface.calls.last())

    surface.state.value =
      fakeFavoritesSnapshot(
        dialog = FavoritesDialog.DeleteSearch("Delete recorded search?", "Delete")
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(FAVORITES_DELETE_CONFIRM_TAG).performClick()
    assertEquals("search-delete:true", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("search-delete:false", surface.calls.last())
  }
}
