package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.COMPACT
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
import uniffi.ehviewer.LicensesSnapshot

/** Longer than the tip of a notice stays. */
private const val NOTICE_MILLIS = 6_000L

/** The licenses page lists the libraries and opens the web page of one with a tap. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class LicensesScreenTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private fun show(snapshot: LicensesSnapshot?): FakeSession {
    val shell = settingsSession()
    shell.licenses = FakeLicensesPage(snapshot)
    rule.show { LicensesScreen(stackEntry("License"), shell) }
    return shell
  }

  @Test
  fun everyLibraryShowsItsVersionAndLicenses() {
    show(FilterFixtures.licenses())
    rule.onNodeWithText("License").assertIsDisplayed()
    rule.onNodeWithText("anyhow").assertIsDisplayed()
    rule.onNodeWithText("1.40.0").assertIsDisplayed()
    rule.onAllNodesWithText("Apache-2.0").assertCountEquals(2)
  }

  @Test
  fun aLibraryWithAWebPageOpensItAndOneWithoutDoesNothing() {
    val shell = show(FilterFixtures.licenses())
    rule.onNodeWithTag(libraryTag(1)).performClick()
    rule.onNodeWithTag(libraryTag(2)).performClick()
    assertEquals(listOf("openLibrary 1"), shell.licenses.calls)
  }

  @Test
  fun aNoticeShowsAndIsDismissed() {
    val shell = show(FilterFixtures.licenses(notice = "No web page"))
    rule.waitForIdle()
    rule.onNodeWithText("No web page").assertIsDisplayed()
    rule.mainClock.advanceTimeBy(NOTICE_MILLIS)
    rule.waitForIdle()
    assertEquals(listOf("dismissNotice"), shell.licenses.calls)
  }

  @Test
  fun aVanishedEntryShowsAnEmptyList() {
    show(null)
    rule.onNodeWithText("anyhow").assertDoesNotExist()
  }
}
