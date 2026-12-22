package moe.tarsin.ehviewer.rust.ui.reader

import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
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
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderMode

/** Gesture tests via [ReaderScreen]: two-finger pinch and single-finger lift continuity. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ZoomGesturesTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  @Test
  fun twoFingerPinchFollowedBySingleFingerLiftPreservesZoomAndPans() {
    val session = FakeReader()
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    composeRule.show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      composeRule.onAllNodesWithTag(pageTag(0)).fetchSemanticsNodes().isNotEmpty()
    }
    composeRule.onNodeWithTag(READER_TAG).performTouchInput {
      val cy = centerY
      down(0, Offset(centerX - 40f, cy))
      down(1, Offset(centerX + 40f, cy))
      moveBy(0, Offset(-80f, 0f))
      moveBy(1, Offset(80f, 0f))
      up(1)
      moveBy(0, Offset(20f, 15f))
      up(0)
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(READER_TAG).performTouchInput { doubleClick(center) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      session.fractions.isNotEmpty()
    }
    assertTrue((session.fractions.single() ?: 0f) > 0.1f)
  }

  @Test
  fun aVerticalPinchZoomsTheWebtoonInsteadOfScrollingIt() {
    val pages = List(20) { readyPage(it) }
    val session = FakeReader(readerSnapshot(reading(pages, mode = ReaderMode.WEBTOON)))
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    composeRule.show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      composeRule.onAllNodesWithTag(pageTag(0)).fetchSemanticsNodes().isNotEmpty()
    }
    // The finger put down first moves away above the one that stays.
    composeRule.onNodeWithTag(READER_TAG).performTouchInput {
      down(0, Offset(centerX, centerY - 60f))
      down(1, Offset(centerX, centerY + 60f))
      repeat(10) { moveBy(0, Offset(0f, -20f)) }
      up(1)
      up(0)
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(READER_TAG).performTouchInput { doubleClick(center) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      session.fractions.isNotEmpty()
    }
    assertTrue((session.fractions.single() ?: 0f) > 0.1f, "zoomed: ${session.fractions}")
    assertTrue(session.calls.none { it.startsWith("shown") }, "not scrolled: ${session.calls}")
  }

  @Test
  fun aSecondFingerPutDownWhileTheWebtoonScrollsZoomsIt() {
    val pages = List(20) { readyPage(it) }
    val session = FakeReader(readerSnapshot(reading(pages, mode = ReaderMode.WEBTOON)))
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    composeRule.show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      composeRule.onAllNodesWithTag(pageTag(0)).fetchSemanticsNodes().isNotEmpty()
    }
    composeRule.onNodeWithTag(READER_TAG).performTouchInput {
      down(0, Offset(centerX, centerY))
      repeat(4) { moveBy(0, Offset(0f, -20f)) }
      down(1, Offset(centerX, centerY + 120f))
      repeat(10) { moveBy(1, Offset(0f, 20f)) }
      up(1)
      up(0)
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(READER_TAG).performTouchInput { doubleClick(center) }
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(50)
      session.fractions.isNotEmpty()
    }
    assertTrue((session.fractions.single() ?: 0f) > 0.1f, "zoomed: ${session.fractions}")
  }
}
