package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import kotlin.test.assertEquals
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
import uniffi.ehviewer.FilterSnapshot
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.StyledText

/** The dialogs with text fields send their inputs to the handles. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class TextDialogTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private fun filter(snapshot: FilterSnapshot): FakeSession {
    val shell = settingsSession()
    shell.filter = FakeFilterPage(snapshot)
    rule.show { FilterScreen(stackEntry("Blockers"), shell, LABELS) }
    return shell
  }

  private fun settings(snapshot: SettingsSnapshot?): FakeSession {
    val shell = settingsSession()
    shell.settings = FakeSettingsPage(snapshot)
    rule.show { SettingsScreen(stackEntry("EH"), SettingsKind.EH, shell, LABELS) }
    return shell
  }

  @Test
  fun theAddDialogSubmitsTheChosenModeAndText() {
    val shell = filter(FilterFixtures.filters().copy(add = FilterFixtures.addDialog()))
    rule.onNodeWithTag(FILTER_MODE_TAG).performClick()
    rule.onNodeWithTag(entryTag("Tag")).performClick()
    rule.onNodeWithTag(FILTER_TEXT_TAG).performTextInput("artist:x")
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    rule.onNodeWithTag(DIALOG_OTHER_TAG).performClick()
    assertEquals(listOf("submitAdd TAG artist:x", "dismissAdd"), shell.filter.calls)
  }

  @Test
  fun theAddDialogShowsWhyItRefusedTheText() {
    filter(FilterFixtures.filters().copy(add = FilterFixtures.addDialog("Text is empty")))
    rule.onNodeWithText("Text is empty").assertIsDisplayed()
  }

  @Test
  fun theSignOutDialogCopiesTheCookiesAndOffersToClearTheRestrictedHost() {
    val dialog =
      SettingsDialog.SignOut(
        StyledText("Keep it safe", emptyList()),
        "ipb_member_id: 1\nigneous: 2",
        "Sign out",
        "Clear igneous",
      )
    val shell = settings(Fixtures.with(Fixtures.eh(), dialog))
    rule.onNodeWithTag(DIALOG_COPY_TAG).performClick()
    rule.onNodeWithTag(DIALOG_OTHER_TAG).performClick()
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("copyCookies", "otherDialog", "confirmDialog"), shell.settings.calls)
  }

  @Test
  fun theSignOutDialogWithoutTheRestrictedHostHasOneButton() {
    val dialog =
      SettingsDialog.SignOut(StyledText("Keep it safe", emptyList()), "a: b", "Sign out", null)
    settings(Fixtures.with(Fixtures.eh(), dialog))
    rule.onAllNodesWithText("Clear igneous").assertCountEquals(0)
    rule.onNodeWithTag(DIALOG_CONFIRM_TAG).assertIsDisplayed()
  }
}
