package moe.tarsin.ehviewer.rust.ui.reader

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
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
import uniffi.ehviewer.PageSize
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderPage

/** Animation loop tests via [ReaderScreen]: bounded play counts, frame caching, and null stop. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class PageAnimationTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")

  @Test
  fun boundedAnimationCachesFramesAndStopsAfterRequestedLoops() {
    val pages =
      listOf(
        ReaderPage(0u, PageState.Ready(7u, listOf(40u, 40u), 2u), PageSize(40u, 60u)),
        readyPage(1),
      )
    val session = FakeReader(readerSnapshot(reading(pages, slider = 1)))
    composeRule.show { ReaderScreen(session.view, labels, onBack = {}) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(30)
      "frame 0 7 1" in session.calls
    }
    repeat(10) {
      composeRule.mainClock.advanceTimeBy(30)
      composeRule.waitForIdle()
    }
    assertEquals(1, session.calls.count { it.startsWith("frame 0 7 ") })
  }

  @Test
  fun animationStopsCleanlyWhenFrameFetchReturnsNull() {
    val pages =
      listOf(
        ReaderPage(0u, PageState.Ready(9u, listOf(40u, 40u, 40u), null), PageSize(40u, 60u)),
        readyPage(1),
      )
    val session = FakeReader(readerSnapshot(reading(pages, slider = 1)))
    session.frameNullAfter = 1
    composeRule.show { ReaderScreen(session.view, labels, onBack = {}) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(30)
      "frame 0 9 2" in session.calls
    }
    repeat(6) {
      composeRule.mainClock.advanceTimeBy(30)
      composeRule.waitForIdle()
    }
    assertTrue("frame 0 9 1" in session.calls)
    assertEquals(2, session.calls.count { it.startsWith("frame 0 9 ") })
  }
}
