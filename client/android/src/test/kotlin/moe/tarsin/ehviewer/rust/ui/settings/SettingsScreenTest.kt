package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.OtherButton
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsSnapshot

/** Longer than the short snackbar. */
private const val SNACKBAR_MILLIS = 6_000L

internal val LABELS = DialogLabels("OK", "Cancel")

/** The settings pages send their inputs to the handle and follow its snapshot. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class SettingsScreenTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private fun show(
    snapshot: SettingsSnapshot?,
    kind: SettingsKind = SettingsKind.EH,
    root: Boolean = false,
  ): FakeSession {
    val shell = settingsSession()
    shell.settings = FakeSettingsPage(snapshot)
    rule.show { SettingsScreen(stackEntry("Settings", root), kind, shell, LABELS) }
    return shell
  }

  private fun tap(id: RowId) {
    rule.onNodeWithTag(preferenceTag(id.name)).performScrollTo().performClick()
    rule.waitForIdle()
  }

  @Test
  fun theHubOpensItsPagesFromRowsWithIcons() {
    val shell = show(Fixtures.hub(), SettingsKind.HUB)
    assertEquals(listOf(SettingsKind.HUB), shell.kinds)
    rule.onNodeWithText("Settings").assertIsDisplayed()
    tap(RowId.PRIVACY)
    tap(RowId.ABOUT)
    tap(RowId.ADVANCED)
    assertEquals(listOf("tap PRIVACY", "tap ABOUT", "tap ADVANCED"), shell.settings.calls)
  }

  @Test
  fun thePageAtTheBottomOpensTheDrawerAndAnInnerPageGoesBack() {
    val root = show(Fixtures.hub(), SettingsKind.HUB, root = true)
    rule.onNodeWithTag(PAGE_MENU_TAG).performClick()
    assertEquals(listOf(true), root.settled)
  }

  @Test
  fun theBackButtonOfAnInnerPageSendsBack() {
    val shell = show(Fixtures.eh())
    rule.onNodeWithTag(PAGE_BACK_TAG).performClick()
    assertEquals(1, shell.backs)
  }

  @Test
  fun aSwitchSendsItsNewValueAndOnlyTheThemeOnesReloadTheTheme() {
    val shell = show(Fixtures.eh())
    tap(RowId.BLACK_DARK_THEME)
    tap(RowId.HARMONIZE_CATEGORY_COLOR)
    tap(RowId.SHOW_VOTE_STATUS)
    assertEquals(
      listOf(
        "setSwitch BLACK_DARK_THEME true",
        "setSwitch HARMONIZE_CATEGORY_COLOR false",
        "setSwitch SHOW_VOTE_STATUS true",
      ),
      shell.settings.calls,
    )
    assertEquals(2, shell.reloads)
  }

  @Test
  fun aChoiceOpensAMenuAndSendsTheValueOfTheEntry() {
    val shell = show(Fixtures.eh())
    tap(RowId.DARK_THEME)
    rule.onNodeWithTag(entryTag("Always on")).performClick()
    tap(RowId.LAUNCH_PAGE)
    rule.onNodeWithTag(entryTag("Toplist")).performClick()
    assertEquals(listOf("choose DARK_THEME 2", "choose LAUNCH_PAGE 3"), shell.settings.calls)
    assertEquals(1, shell.reloads)
  }

  @Test
  fun aSliderStoresItsValueWhenReleased() {
    val shell = show(Fixtures.eh())
    rule.onNodeWithText("40").performScrollTo().assertIsDisplayed()
    val slider =
      SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo) and
        hasAnyAncestor(hasTestTag(preferenceTag(RowId.LIST_THUMB_SIZE.name)))
    rule.onNode(slider).performSemanticsAction(SemanticsActions.SetProgress) { it(45f) }
    rule.waitForIdle()
    assertEquals(listOf("slide LIST_THUMB_SIZE 45"), shell.settings.calls)
    rule.onNodeWithText("45").assertIsDisplayed()
  }

  @Test
  fun aMovedSliderShowsWhatItsPositionStandsFor() {
    val shell = show(Fixtures.timeoutSpeed(), SettingsKind.DOWNLOAD)
    val slider =
      SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo) and
        hasAnyAncestor(hasTestTag(preferenceTag(RowId.TIMEOUT_SPEED.name)))
    rule.onNode(slider).performSemanticsAction(SemanticsActions.SetProgress) { it(8f) }
    rule.waitForIdle()
    assertEquals(listOf("slide TIMEOUT_SPEED 8"), shell.settings.calls)
    rule.onNodeWithText("256").assertIsDisplayed()
  }

  @Test
  fun aLanguageIsPickedByItsOwnName() {
    val shell = show(Fixtures.advanced(), SettingsKind.ADVANCED)
    tap(RowId.APP_LANGUAGE)
    rule.onNodeWithTag(entryTag("English")).performClick()
    assertEquals(listOf("chooseLanguage en"), shell.settings.calls)
  }

  @Test
  fun linksActionsAndInfoRowsReactAsTheirKindsSay() {
    val shell = show(Fixtures.about(), SettingsKind.ABOUT)
    tap(RowId.LATEST_RELEASE)
    tap(RowId.LICENSE)
    tap(RowId.DECLARATION)
    tap(RowId.AUTHOR)
    tap(RowId.CHECK_FOR_UPDATES)
    assertEquals(
      listOf(
        "openLink https://github.com/example/EhViewer/releases",
        "tap LICENSE",
        "tap CHECK_FOR_UPDATES",
      ),
      shell.settings.calls,
    )
  }

  @Test
  fun aDisabledRowDoesNotReact() {
    val disabled =
      Fixtures.privacy(
        Fixtures.privacyOffRows.map {
          if (it.id == RowId.SECURITY) it.copy(enabled = false) else it
        }
      )
    val shell = show(disabled, SettingsKind.PRIVACY)
    tap(RowId.SECURITY)
    assertTrue(shell.settings.calls.isEmpty())
    tap(RowId.CLEAR_SEARCH_HISTORY)
    assertEquals(listOf("tap CLEAR_SEARCH_HISTORY"), shell.settings.calls)
  }

  @Test
  fun aNoticeShowsOnceAndIsDismissed() {
    val shell = show(Fixtures.with(Fixtures.eh(), notice = "Search history cleared"))
    rule.waitForIdle()
    rule.onNodeWithText("Search history cleared").assertIsDisplayed()
    rule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
    rule.waitForIdle()
    assertEquals(listOf("dismissNotice"), shell.settings.calls)
  }

  @Test
  fun aPageWhoseEntryLeftTheStackShowsNothingAndKeepsTheLastSnapshot() {
    val shell = show(Fixtures.eh())
    rule.onNodeWithText("Dark theme").assertIsDisplayed()
    shell.settings.current = null
    shell.changes.tryEmit(ENTRY)
    rule.waitForIdle()
    rule.onNodeWithText("Dark theme").assertIsDisplayed()
  }

  @Test
  fun theSnapshotFollowsTheEntrysChangeNotices() {
    val shell = show(Fixtures.eh())
    shell.settings.current = Fixtures.privacy()
    shell.changes.tryEmit(ENTRY + 1uL)
    rule.waitForIdle()
    rule.onNodeWithText("Dark theme").assertIsDisplayed()
    shell.changes.tryEmit(ENTRY)
    rule.waitForIdle()
    rule.onNodeWithText("Dark theme").assertIsNotDisplayed()
    rule.onNodeWithTag(preferenceTag(RowId.CLEAR_SEARCH_HISTORY.name)).assertIsDisplayed()
  }

  @Test
  fun aBusyPageShowsProgress() {
    show(Fixtures.about(busy = true), SettingsKind.ABOUT)
    rule.onNodeWithTag(SETTINGS_BUSY_TAG).assertIsDisplayed()
  }

  private fun confirm(other: OtherButton?, title: String? = "Warning") =
    SettingsDialog.Confirm(title, null, "Some text", "Pick", other)

  @Test
  fun aConfirmDialogConfirmsAndItsOtherButtonActsOrDismisses() {
    val shell =
      show(
        Fixtures.with(Fixtures.download(), confirm(OtherButton("Reset", true))),
        SettingsKind.DOWNLOAD,
      )
    rule.onNodeWithText("Some text").assertIsDisplayed()
    rule.onNodeWithText("Warning").assertIsDisplayed()
    rule.onNodeWithTag(DIALOG_OTHER_TAG).performClick()
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("otherDialog", "confirmDialog"), shell.settings.calls)
  }

  @Test
  fun aDialogWhoseOtherButtonIsACancelShowsThePlatformsText() {
    val shell = show(Fixtures.with(Fixtures.privacy(), confirm(OtherButton(null, false), null)))
    rule.onNodeWithText("Cancel").performClick()
    assertEquals(listOf("dismissDialog"), shell.settings.calls)
  }

  @Test
  fun aVersionDialogShowsTheHeadingAndTheChangelog() {
    val dialog =
      SettingsDialog.Confirm(
        "New version",
        "v1.2",
        "Fixed things",
        "Download",
        OtherButton(null, false),
      )
    show(Fixtures.with(Fixtures.about(), dialog), SettingsKind.ABOUT)
    rule.onNodeWithText("v1.2").assertIsDisplayed()
    rule.onNodeWithText("Fixed things").assertIsDisplayed()
  }

  @Test
  fun aChoiceDialogPicksAnItem() {
    val dialog =
      SettingsDialog.Choose("Default favorites", listOf("Disabled", "Local", "Favorites 0"), 1)
    val shell = show(Fixtures.with(Fixtures.eh(), dialog))
    rule.onNodeWithTag(dialogItemTag(2)).performClick()
    assertEquals(listOf("pickItem 2"), shell.settings.calls)
  }

  @Test
  fun theTimeDialogReturnsThePickedTimeOrDismisses() {
    val dialog = SettingsDialog.Time("Set time", 8, 30)
    val shell = show(Fixtures.with(Fixtures.eh(), dialog))
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    rule.onNodeWithTag(DIALOG_OTHER_TAG).performClick()
    assertEquals(listOf("pickTime 8 30", "dismissDialog"), shell.settings.calls)
  }
}
