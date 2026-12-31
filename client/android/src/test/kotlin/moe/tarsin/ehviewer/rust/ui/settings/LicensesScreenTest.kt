package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlin.test.assertEquals
import kotlin.test.assertTrue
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
import uniffi.ehviewer.LibraryEntry
import uniffi.ehviewer.LicensesSnapshot

/** Longer than the tip of a notice stays. */
private const val NOTICE_MILLIS = 6_000L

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
  fun licensesThatDoNotFitOnALineWrapToTheNext() {
    val names = listOf("Apache-2.0", "BSD-3-Clause", "Unicode-3.0", "bzip2-1.0.6", "MPL-2.0")
    val licenses = names + names.map { "$it WITH LLVM-exception" }
    show(LicensesSnapshot(listOf(LibraryEntry("many", "1.0.0", licenses, false)), null))
    // The row merges its texts, so the chips are found in the unmerged tree.
    fun chip(license: String) = rule.onNodeWithText(license, useUnmergedTree = true)
    for (license in licenses) chip(license).assertIsDisplayed()
    val first = chip(licenses.first()).getBoundsInRoot()
    val last = chip(licenses.last()).getBoundsInRoot()
    assertTrue(last.top >= first.bottom)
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
