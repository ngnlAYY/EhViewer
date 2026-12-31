package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.showRestorable
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.FilterSnapshot

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class FilterScreenTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private fun show(snapshot: FilterSnapshot?, animate: Boolean = true): FakeSession {
    val shell = settingsSession()
    shell.filter = FakeFilterPage(snapshot)
    rule.show(DefaultThemeSnapshot.copy(animateItems = animate)) {
      FilterScreen(stackEntry("Blockers"), shell, LABELS)
    }
    return shell
  }

  @Test
  fun theFiltersShowByModeAndTapsFlipOrDeleteThem() {
    val shell = show(FilterFixtures.filters())
    rule.onNodeWithText("Title").assertIsDisplayed()
    rule.onNodeWithText("sample title").performClick()
    rule.onNodeWithTag(filterDeleteTag(3)).performClick()
    assertEquals(listOf("toggle 1", "delete 3"), shell.filter.calls)
  }

  @Test
  fun theListWithoutAnimationsShowsTheSameRows() {
    val shell = show(FilterFixtures.filters(), animate = false)
    rule.onNodeWithText("uploader").performClick()
    assertEquals(listOf("toggle 3"), shell.filter.calls)
  }

  @Test
  fun theEmptyListShowsTheTipAndTheButtonsAddAndAskForHelp() {
    val shell = show(FilterFixtures.empty())
    rule.onNodeWithTag(FILTER_TIP_TAG).assertIsDisplayed()
    rule.onNodeWithTag(FILTER_ADD_TAG).performClick()
    rule.onNodeWithTag(FILTER_HELP_TAG).performClick()
    assertEquals(listOf("addTapped", "showHelp"), shell.filter.calls)
  }

  @Test
  fun theFilterBeingAddedOutlivesTheActivity() {
    val shell = settingsSession()
    shell.filter = FakeFilterPage(FilterFixtures.filters().copy(add = FilterFixtures.addDialog()))
    val recreate = rule.showRestorable { FilterScreen(stackEntry("Blockers"), shell, LABELS) }
    rule.onNodeWithTag(FILTER_MODE_TAG).performClick()
    rule.onNodeWithTag(entryTag("Uploader")).performClick()
    rule.onNodeWithTag(FILTER_TEXT_TAG).performTextInput("alice")
    recreate()
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("submitAdd UPLOADER alice"), shell.filter.calls)
  }

  @Test
  fun aListThatIsNotLoadedShowsNothing() {
    show(FilterFixtures.filters().copy(loaded = false))
    rule.onNodeWithText("Title").assertDoesNotExist()
  }

  @Test
  fun aVanishedEntryShowsAnEmptyPage() {
    show(null)
    rule.onNodeWithTag(FILTER_ADD_TAG).assertIsDisplayed()
  }

  @Test
  fun theDeleteConfirmationDeletesOrCancels() {
    val shell = show(FilterFixtures.filters().copy(confirm = FilterFixtures.deleteDialog()))
    rule.onNodeWithText("Delete blocker \"sample title\"?").assertIsDisplayed()
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    rule.onNodeWithTag(DIALOG_OTHER_TAG).performClick()
    assertEquals(listOf("confirmDelete", "cancelDelete"), shell.filter.calls)
  }

  @Test
  fun theHelpDialogExplainsTheModesAndCloses() {
    val shell = show(FilterFixtures.filters().copy(help = FilterFixtures.helpDialog()))
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("dismissHelp"), shell.filter.calls)
  }

  @Test
  fun aFailureShowsOnceAndIsDismissed() {
    val shell = show(FilterFixtures.filters().copy(notice = "Could not store"))
    rule.onNodeWithText("Could not store").assertIsDisplayed()
    rule.mainClock.advanceTimeBy(6_000L)
    rule.waitForIdle()
    assertEquals(listOf("dismissNotice"), shell.filter.calls)
  }
}
