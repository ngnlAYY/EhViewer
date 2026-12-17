package moe.tarsin.ehviewer.rust.ui.screen.progress

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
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
import uniffi.ehviewer.ProgressSnapshot

/**
 * The progress screen in the states and configurations of the original's baselines of the directory
 * `progress`: the spinner, a broken link and a failed request, each at the compact phone and, for
 * two of them, the expanded tablet; a tap on an error shows what the session answers.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class ProgressScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun render(session: FakeProgressSession) = composeRule.show { ProgressScreen(session) }

  private val wrong = ProgressSnapshot(WRONG)
  private val failed = ProgressSnapshot("Request failed")

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidGid() {
    render(FakeProgressSession(wrong))
    composeRule.capture("progress", "compact_invalid_gid")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidToken() {
    render(FakeProgressSession(wrong))
    composeRule.capture("progress", "compact_invalid_token")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidPage() {
    render(FakeProgressSession(wrong))
    composeRule.capture("progress", "compact_invalid_page")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInvalidRetried() {
    val session = FakeProgressSession(wrong, afterRetry = wrong)
    render(session)
    composeRule.onNodeWithText(WRONG).performClick()
    assertEquals(1, session.retries)
    composeRule.capture("progress", "compact_invalid_retried")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedInvalidGid() {
    render(FakeProgressSession(wrong))
    composeRule.capture("progress", "expanded_invalid_gid")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLoading() {
    render(FakeProgressSession())
    composeRule.capture("progress", "compact_loading")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailed() {
    render(FakeProgressSession(failed))
    composeRule.capture("progress", "compact_failed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailedRetried() {
    val session = FakeProgressSession(failed, afterRetry = ProgressSnapshot(null))
    render(session)
    composeRule.onNodeWithText("Request failed").performClick()
    composeRule.capture("progress", "compact_failed_retried")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedFailed() {
    render(FakeProgressSession(failed))
    composeRule.capture("progress", "expanded_failed")
  }
}
