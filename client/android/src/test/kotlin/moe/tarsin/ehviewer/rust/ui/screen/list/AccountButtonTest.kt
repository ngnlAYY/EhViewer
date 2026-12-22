package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.*
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.snapshot
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.*

/** The account button of the search bar, the dialogs it opens and the dialogs of the search. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class AccountButtonTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val dark = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)
  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()

  private fun show(snapshot: ListSearchSnapshot, theme: ThemeSnapshot = light): FakeSearchSurface {
    val search = FakeSearchSurface(snapshot)
    val list = FakeSurface(fakeList())
    composeRule.show(theme) {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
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
    return search
  }

  private fun account(dialog: AccountDialog? = null, notice: String? = null) =
    fakeSearch(account = AccountSnapshot(true, "https://avatar.test/a.png", dialog, notice))

  private fun loaded(
    summary: LimitsSummary,
    meter: Float? = 0.5f,
    refreshing: Boolean = false,
    reset: ResetButton? = ResetButton("Spend 40 GP to reset", "Reset"),
  ) =
    AccountDialog.Limits(
      "Image Limits",
      LimitsBody.Loaded(meter, summary, "Current Funds:", refreshing, 1200, 30, reset),
    )

  private val counted = LimitsSummary.Count("Used:", 120, 5000)

  @Test
  fun aSignedInAccountShowsItsAvatarAndAFailedAvatarShowsAPerson() {
    show(account())
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(AVATAR_TAG, useUnmergedTree = true).assertIsDisplayed()
    assertEquals(listOf("https://avatar.test/a.png"), images.pictures)
  }

  @Test
  fun anAvatarThatDoesNotLoadLeavesThePerson() {
    images.failing = setOf("https://avatar.test/a.png")
    show(account())
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(AVATAR_TAG, useUnmergedTree = true).assertDoesNotExist()
    composeRule.onNodeWithTag(ACCOUNT_BUTTON_TAG).assertIsDisplayed()
  }

  @Test
  fun anAccountWithoutAnAvatarAndAGuestHaveTheirIcons() {
    val search = show(fakeSearch(account = AccountSnapshot(true, null, null, null)))
    composeRule.onNodeWithTag(AVATAR_TAG, useUnmergedTree = true).assertDoesNotExist()
    search.state.value = fakeSearch(account = AccountSnapshot(false, null, null, null))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(ACCOUNT_BUTTON_TAG).performClick()
    assertEquals("account", search.calls.last())
  }

  @Test
  fun theLimitsDialogShowsTheCountedLimitsAndResets() {
    val search = show(account(loaded(counted)))
    composeRule.onNodeWithText("Image Limits").assertIsDisplayed()
    composeRule.onNodeWithText("Current Funds:").assertIsDisplayed()
    composeRule.capture("avatar", "limits_counted")
    composeRule.onNodeWithTag(RESET_BUTTON_TAG).performClick()
    assertEquals("reset", search.calls.last())
  }

  @Test
  fun theLimitsDialogInTheDarkTheme() {
    show(account(loaded(counted)), dark)
    composeRule.capture("avatar", "limits_counted_dark")
  }

  @Test
  fun restrictedAndNormalLimitsShowTheirText() {
    val search =
      show(account(loaded(LimitsSummary.Restricted("Restricted"), meter = null, reset = null)))
    composeRule.onNodeWithText("Restricted").assertIsDisplayed()
    composeRule.onNodeWithTag(RESET_BUTTON_TAG).assertDoesNotExist()
    search.state.value = account(loaded(LimitsSummary.Normal("Normal"), refreshing = true))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Normal").assertIsDisplayed()
    composeRule.capture("avatar", "limits_reloading")
  }

  @Test
  fun theLimitsDialogShowsALoadAndAFailure() {
    val search =
      show(account(AccountDialog.Limits("Image Limits", LimitsBody.Loading("Loading..."))))
    composeRule.onNodeWithTag(LIMITS_SPINNER_TAG).assertIsDisplayed()
    composeRule.capture("avatar", "limits_loading")
    search.state.value =
      account(AccountDialog.Limits("Image Limits", LimitsBody.Failed("No network")))
    composeRule.waitForIdle()
    composeRule.onNodeWithText("No network").assertIsDisplayed()
    composeRule.capture("avatar", "limits_failed")
  }

  @Test
  fun aGuestIsAskedToSignIn() {
    val search = show(account(AccountDialog.SignIn("Sign in to see the limits", "Sign in")))
    composeRule.onNodeWithText("Sign in to see the limits").assertIsDisplayed()
    composeRule.capture("avatar", "sign_in")
    composeRule.onNodeWithTag(SIGN_IN_BUTTON_TAG).performClick()
    assertEquals("sign-in", search.calls.last())
  }

  @Test
  fun anAccountNoticeShowsAndIsDismissed() {
    val search = show(account(notice = "Reset failed"))
    composeRule.onNodeWithText("Reset failed").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(10_000)
    assertTrue("dismiss-account-notice" in search.calls)
  }

  @Test
  fun aSearchNoticeShowsAndIsDismissed() {
    val search = show(fakeSearch(notice = "Saved"))
    composeRule.onNodeWithText("Saved").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(10_000)
    assertTrue("dismiss-notice" in search.calls)
  }

  @Test
  fun thePageRangeDialogSendsTheEditedRangeAndItsAnswers() {
    val dialog = SearchDialog.PageRange("Pages", 0, 0, "-", "P", null)
    val search = show(fakeSearch(dialog = dialog))
    composeRule.onNodeWithText("Pages").assertIsDisplayed()
    composeRule.onNodeWithTag(RANGE_FROM_TAG).performTextInput("5")
    composeRule.onNodeWithTag(RANGE_TO_TAG).performTextInput("20")
    composeRule.waitForIdle()
    assertEquals("edit-range:5:20", search.calls.last())
    composeRule.onNodeWithTag(SEARCH_CONFIRM_TAG).performClick()
    composeRule.onNodeWithTag(SEARCH_DISMISS_TAG).performClick()
    assertEquals(listOf("submit-range", "cancel"), search.calls.takeLast(2))
  }

  @Test
  fun thePageRangeDialogFollowsRustAndShowsItsError() {
    val search =
      show(fakeSearch(dialog = SearchDialog.PageRange("Pages", 5, 9, "-", "P", "Too narrow")))
    composeRule.onNodeWithText("Too narrow").assertIsDisplayed()
    composeRule.capture("search_bar", "page_range_error")
    search.state.value = fakeSearch(dialog = SearchDialog.PageRange("Pages", 0, 30, "-", "P", null))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(RANGE_FROM_TAG).performTextReplacement("")
    composeRule.waitForIdle()
    assertEquals("edit-range:0:30", search.calls.last())
  }

  @Test
  fun theQuickHelpDialogDismisses() {
    val search = show(fakeSearch(dialog = SearchDialog.QuickHelp("Quick search", "Saves a search")))
    composeRule.onNodeWithText("Saves a search").assertIsDisplayed()
    composeRule.capture("search_bar", "quick_help")
    composeRule.onNodeWithTag(SEARCH_CONFIRM_TAG).performClick()
    assertEquals("cancel", search.calls.last())
  }

  @Test
  fun theQuickNameDialogSubmitsTheNameAndTheProgressChoice() {
    val dialog = SearchDialog.QuickName("Add", "Name", "Seed", "Save the progress", false, "Taken")
    val search = show(fakeSearch(dialog = dialog))
    composeRule.onNodeWithText("Taken").assertIsDisplayed()
    composeRule.capture("search_bar", "quick_name")
    composeRule.onNodeWithTag(QUICK_NAME_TAG).performTextInput("2")
    composeRule.onNodeWithTag(QUICK_PROGRESS_TAG).performClick()
    composeRule.onNodeWithTag(SEARCH_CONFIRM_TAG).performClick()
    assertEquals("quick-name:Seed2:true", search.calls.last())
    composeRule.onNodeWithTag(SEARCH_DISMISS_TAG).performClick()
    assertEquals("cancel", search.calls.last())
  }

  @Test
  fun theQuestionsAnswerTheirSurface() {
    val search = show(fakeSearch(dialog = SearchDialog.DeleteQuick("Delete Alpha?", "Delete")))
    composeRule.onNodeWithText("Delete Alpha?").assertIsDisplayed()
    composeRule.capture("search_bar", "quick_delete")
    composeRule.onNodeWithTag(SEARCH_CONFIRM_TAG).performClick()
    assertEquals("quick-delete:true", search.calls.last())
    composeRule.onNodeWithTag(SEARCH_DISMISS_TAG).performClick()
    assertEquals("quick-delete:false", search.calls.last())
    search.state.value = fakeSearch(dialog = SearchDialog.DeleteSearch("Delete alpine?", "Delete"))
    composeRule.waitForIdle()
    composeRule.capture("search_bar", "delete_confirmation")
    composeRule.onNodeWithTag(SEARCH_CONFIRM_TAG).performClick()
    assertEquals("search-delete:true", search.calls.last())
  }
}
