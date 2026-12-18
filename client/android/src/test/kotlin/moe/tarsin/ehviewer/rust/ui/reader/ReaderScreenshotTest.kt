package moe.tarsin.ehviewer.rust.ui.reader

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderDialog
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsPage

/** A baseline for each state of the reader screen and its sheets and dialogs. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ReaderScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")

  /** Shows [snapshot] and waits until the pages [drawn] have their pixels on the screen. */
  private fun show(
    snapshot: uniffi.ehviewer.ReaderSnapshot,
    drawn: List<Int> = listOf(0),
  ): FakeReaderSession {
    val session = FakeReaderSession(snapshot)
    composeRule.show { ReaderScreen(session, labels) }
    for (index in drawn) {
      composeRule.waitUntil(LOAD_TIMEOUT) {
        composeRule.mainClock.advanceTimeBy(50)
        composeRule.onAllNodesWithTag(pageTag(index)).fetchSemanticsNodes().isNotEmpty()
      }
    }
    composeRule.waitForIdle()
    return session
  }

  @Test
  fun thePagesShowTheCurrentPageAndItsNumber() {
    show(readerSnapshot())
    composeRule.onNodeWithText("1 / 3").assertIsDisplayed()
    composeRule.capture("reader", "pages")
  }

  @Test
  fun theNewUserOverlayNamesTheTapZones() {
    show(readerSnapshot(reading(overlay = true)))
    composeRule.capture("reader", "new_user_overlay")
  }

  @Test
  fun aTapShowsTheBars() {
    show(readerSnapshot(reading(bars = true)))
    composeRule.capture("reader", "tap_shows_bars")
  }

  @Test
  fun theBarsOfALeftToRightReader() {
    show(
      readerSnapshot(reading(bars = true, mode = ReaderMode.LEFT_TO_RIGHT, slider = 2)),
      drawn = listOf(1),
    )
    composeRule.capture("reader", "bars_left_to_right")
  }

  @Test
  fun thePasswordDialog() {
    show(readerSnapshot(ReaderBody.Locked, ReaderDialog.Password(null, false)), drawn = emptyList())
    composeRule.capture("reader", "password")
  }

  @Test
  fun theEmptyPasswordIsRefused() {
    show(
      readerSnapshot(ReaderBody.Locked, ReaderDialog.Password("Password can't be empty", false)),
      drawn = emptyList(),
    )
    composeRule.capture("reader", "password_empty")
  }

  @Test
  fun aWrongPasswordIsRefused() {
    show(
      readerSnapshot(ReaderBody.Locked, ReaderDialog.Password("Password is wrong", false)),
      drawn = emptyList(),
    )
    composeRule.capture("reader", "password_wrong")
  }

  @Test
  fun anArchiveThatIsGoneShowsItsPath() {
    show(
      readerSnapshot(ReaderBody.Failed("/storage/emulated/0/missing.cbz (No such file)")),
      drawn = emptyList(),
    )
    composeRule.capture("reader", "missing_archive")
  }

  @Test
  fun theReaderOpening() {
    show(readerSnapshot(ReaderBody.Opening), drawn = emptyList())
    composeRule.capture("reader", "opening")
  }

  @Test
  fun aLoadingPageShowsItsProgressAndAFailedOneItsRetry() {
    val pages =
      listOf(ReaderPage(0u, PageState.Loading(0.4f), null), ReaderPage(1u, PageState.Wait, null))
    show(readerSnapshot(reading(pages)), drawn = emptyList())
    composeRule.capture("reader", "page_loading", settle = false)
  }

  @Test
  fun aFailedPageOffersARetry() {
    val pages = listOf(ReaderPage(0u, PageState.Failed("The image couldn't be loaded"), null))
    show(readerSnapshot(reading(pages)), drawn = emptyList())
    composeRule.capture("reader", "page_failed")
  }

  @Test
  fun theWebtoonShowsThePagesInAColumn() {
    show(readerSnapshot(reading(mode = ReaderMode.WEBTOON)), drawn = listOf(0, 1))
    composeRule.capture("reader", "webtoon")
  }

  @Test
  fun theSecondPageOfThePager() {
    val session = show(readerSnapshot(reading(slider = 1)))
    session.moves += ReaderMove.To(1u)
    session.update { it.copy(seekbar = false) }
    composeRule.waitUntil(LOAD_TIMEOUT) {
      composeRule.mainClock.advanceTimeBy(50)
      "shown 1" in session.calls &&
        composeRule.onAllNodesWithTag(pageTag(1)).fetchSemanticsNodes().isNotEmpty()
    }
    composeRule.capture("reader", "page_two")
  }

  @Test
  fun thePageSheetListsTheActionsOfThePage() {
    show(readerSnapshot(dialog = ReaderDialog.Page(0u)))
    composeRule.onNodeWithTag(pageActionTag("save")).assertIsDisplayed()
    composeRule.capture("page_actions", "page_sheet")
  }

  @Test
  fun theSavedNoticeNamesThePath() {
    show(readerSnapshot(notice = "Image saved to Pictures/EhViewer/Reader - 1.png"))
    composeRule.capture("page_actions", "saved")
  }

  @Test
  fun theCannotSaveNotice() {
    show(readerSnapshot(notice = "Can't save the image"))
    composeRule.capture("page_actions", "cannot_save")
  }

  @Test
  fun theModeSettings() {
    show(readerSnapshot(reading(bars = true), ReaderDialog.Settings(ReaderSettingsPage.MODE)))
    composeRule.onNodeWithTag(settingsTabTag(0)).performClick()
    composeRule.capture("reader", "settings_mode")
  }

  @Test
  fun theGeneralSettings() {
    show(readerSnapshot(reading(bars = true), ReaderDialog.Settings(ReaderSettingsPage.GENERAL)))
    composeRule.capture("reader", "settings_general")
  }

  @Test
  fun theColorFilterSettingsLetThePagesShowThrough() {
    val settings =
      settingsView()
        .copy(customBrightness = true, colorFilter = true, colorFilterValue = 0x80FF8000u)
    show(
      readerSnapshot(
        reading(bars = false),
        ReaderDialog.Settings(ReaderSettingsPage.COLOR_FILTER),
        settings = settings,
      )
    )
    composeRule.capture("reader", "settings_color_filter")
  }

  private companion object {
    const val LOAD_TIMEOUT = 10_000L
  }
}
