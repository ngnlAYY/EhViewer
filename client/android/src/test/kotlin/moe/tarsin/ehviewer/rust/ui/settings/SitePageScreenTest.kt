package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.LocalSnackbarFabPadding
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.WithTips
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The site page screen over a session whose snapshot the test sets and whose inputs it records. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class SitePageScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun show(session: FakeSitePageSession, title: String = MY_TAGS) {
    composeRule.setContent {
      EhTheme { WithTips { SitePageScreen(session.view, title, onBack = session::back) } }
    }
    composeRule.waitForIdle()
  }

  @Test
  fun theBarShowsTheEntrysTitleAndGoesBack() {
    val session = FakeSitePageSession()
    show(session)
    composeRule.onNodeWithText("My tags").assertIsDisplayed()
    composeRule.onNodeWithTag(APPLY_TAG).assertDoesNotExist()
    composeRule.onNode(hasClickAction()).performClick()
    assertEquals(listOf("back"), session.calls)
  }

  @Test
  fun theConfigurationPageAppliesFromTheBar() {
    val session = FakeSitePageSession(configSnapshot())
    show(session, USER_CONFIG)
    composeRule.onNodeWithText("EHentai settings").assertIsDisplayed()
    composeRule.onNodeWithTag(APPLY_TAG).performClick()
    assertEquals(listOf("apply"), session.calls)
  }

  @Test
  fun theTipShowsOnceAndIsDismissedTowardsRust() {
    val session = FakeSitePageSession(configSnapshot("Tap the check mark to save the settings"))
    show(session, USER_CONFIG)
    composeRule.onNodeWithText("Tap the check mark to save the settings").assertIsDisplayed()
    assertEquals(listOf("dismiss"), session.calls)
  }

  @Test
  fun theAreaBelowTheBarIsGivenToThePageInPixels() {
    val session = FakeSitePageSession()
    show(session)
    val area = session.areas.distinct().single()
    // 411 by 891 dp at xhdpi (2x): the window below the status bar and the top bar.
    assertEquals(0, area.left)
    assertEquals(822, area.width)
    assertTrue(area.top > 0 && area.top + area.height == 1782, area.toString())
  }

  @Test
  fun theAreaEndsAboveTheSnackbarWhileOneShows() {
    val session = FakeSitePageSession()
    val snackbar = mutableStateOf(0.dp)
    composeRule.setContent {
      EhTheme {
        WithTips {
          CompositionLocalProvider(LocalSnackbarFabPadding provides snackbar) {
            // As over a navigation bar, the area ends above the window's bottom.
            Box(Modifier.padding(bottom = 24.dp)) {
              SitePageScreen(session.view, MY_TAGS, onBack = session::back)
            }
          }
        }
      }
    }
    composeRule.waitForIdle()
    val full = session.areas.last()
    assertEquals(1782 - 48, full.top + full.height)

    snackbar.value = 80.dp
    composeRule.waitForIdle()
    // 80 dp from the window's bottom cover 56 dp of the area.
    assertEquals(full.copy(height = full.height - 112), session.areas.last())

    snackbar.value = 0.dp
    composeRule.waitForIdle()
    assertEquals(full, session.areas.last())
  }

  @Test
  fun aPlatformWithoutAPageReportsNoArea() {
    val session = FakeSitePageSession(sitePageSnapshot(available = false))
    show(session)
    assertTrue(session.areas.isEmpty())
  }

  @Test
  fun anEntryThatLeftTheStackShowsNothing() {
    val session = FakeSitePageSession(null)
    show(session)
    assertTrue(session.areas.isEmpty())
    composeRule.onNode(hasClickAction()).assertDoesNotExist()
  }
}
