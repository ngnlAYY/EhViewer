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
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderPage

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
        ReaderPage(0u, ready(7u, frameMillis = listOf(40u, 40u), plays = 2u), PageSize(40u, 60u)),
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

  private fun advanceUntil(condition: () -> Boolean) =
    composeRule.waitUntil(5_000) {
      composeRule.mainClock.advanceTimeBy(30)
      condition()
    }

  private fun advance(frames: Int) =
    repeat(frames) {
      composeRule.mainClock.advanceTimeBy(30)
      composeRule.waitForIdle()
    }

  private fun FakeReader.count(call: String) = calls.count { it == call }

  /** A reader on a looping page of three frames, of which only the second can be fetched. */
  private fun showDamagedLoop(): FakeReader {
    val pages =
      listOf(
        ReaderPage(
          0u,
          ready(9u, frameMillis = listOf(40u, 40u, 40u), plays = null),
          PageSize(40u, 60u),
        ),
        readyPage(1),
      )
    val session = FakeReader(readerSnapshot(reading(pages, slider = 1)))
    session.frameNullAfter = 1
    // The animation never ends, so the test drives the clock.
    composeRule.mainClock.autoAdvance = false
    composeRule.show { ReaderScreen(session.view, labels, onBack = {}) }
    return session
  }

  @Test
  fun aFrameThatCannotBeFetchedEndsThatPlayAndTheNextStartsFromTheFirst() {
    val session = showDamagedLoop()
    advanceUntil { session.count("frame 0 9 2") >= 3 }
    assertEquals(1, session.count("frame 0 9 1"))
    assertEquals(0, session.count("frame 0 9 0"))
  }

  @Test
  fun anAnimationStopsWhileItsPageIsOffScreen() {
    val session = showDamagedLoop()
    advanceUntil { session.count("frame 0 9 2") >= 2 }
    session.move(ReaderMove.To(1u))
    advanceUntil { "shown 1" in session.calls }
    // Lets the page turn end.
    advance(40)
    val asked = session.count("frame 0 9 2")
    advance(20)
    assertEquals(asked, session.count("frame 0 9 2"))
  }

  @Test
  fun anAnimationWithoutASecondFrameStops() {
    val pages =
      listOf(
        ReaderPage(0u, ready(9u, frameMillis = listOf(40u, 40u), plays = null), PageSize(40u, 60u)),
        readyPage(1),
      )
    val session = FakeReader(readerSnapshot(reading(pages, slider = 1)))
    session.frameNullAfter = 0
    composeRule.show { ReaderScreen(session.view, labels, onBack = {}) }
    advanceUntil { "frame 0 9 1" in session.calls }
    advance(6)
    assertEquals(1, session.calls.count { it.startsWith("frame 0 9 ") })
  }

  @Test
  fun anAnimationOnANeighbourPageStartsWhenItIsSeen() {
    val pages =
      listOf(
        readyPage(0),
        ReaderPage(1u, ready(7u, frameMillis = listOf(40u, 40u), plays = 1u), PageSize(40u, 60u)),
      )
    val session = FakeReader(readerSnapshot(reading(pages, slider = 1)))
    composeRule.show { ReaderScreen(session.view, labels, onBack = {}) }
    advanceUntil { "image 1" in session.calls }
    advance(10)
    assertTrue(session.calls.none { it.startsWith("frame 1 ") })
    session.move(ReaderMove.To(1u))
    advanceUntil { "frame 1 7 1" in session.calls }
  }
}
