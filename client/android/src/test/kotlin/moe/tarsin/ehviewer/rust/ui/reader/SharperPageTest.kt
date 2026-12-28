package moe.tarsin.ehviewer.rust.ui.reader

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import java.util.concurrent.CountDownLatch
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.After
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.PageSize
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderPage

private const val SHARPER_COLOR = 0xFF6A1B9Au

/** A page of the reader that Rust gives fewer pixels than it has. */
private data class LargePage(val width: Int, val height: Int, val layout: PageSize)

/** A portrait page whose pixels are just wider than the compact screen. */
private val PORTRAIT = LargePage(900, 1200, PageSize(3000u, 4000u))

/** A square page with fewer pixels than the column draws. */
private val SQUARE = LargePage(300, 300, PageSize(3000u, 3000u))

/** The compact screen is 822 pixels wide. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class SharperPageTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val gate = CountDownLatch(1)

  /** A decode still held by the gate would hold the dispatcher of the tests after this one. */
  @After
  fun openGate() {
    gate.countDown()
  }

  private fun FakeReader.page(index: Int, page: LargePage): ReaderPage {
    val image = (index + 1).toULong()
    uploaded[image] =
      solidImage(PageColors[index % 3], page.width, page.height).toPageBitmap(page.layout)
    return ReaderPage(index.toUInt(), ready(image, page.layout, sharper = true), page.layout)
  }

  private fun reader(vararg pages: LargePage, mode: ReaderMode = ReaderMode.RIGHT_TO_LEFT) =
    FakeReader(null).also { session ->
      val sent = pages.mapIndexed { index, page -> session.page(index, page) }
      session.state.value = readerSnapshot(reading(sent, mode = mode))
      session.sharperImage = solidImage(SHARPER_COLOR, 1200, 1600)
    }

  private fun show(session: FakeReader): FakeReader {
    composeRule.show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.waitForIdle()
    return session
  }

  private fun FakeReader.strips(index: Int) = uploaded.getValue((index + 1).toULong()).sharper

  private fun FakeReader.asked() = calls.filter { it.startsWith("sharper ") }

  private fun until(condition: () -> Boolean) {
    composeRule.waitUntil(10_000) {
      composeRule.mainClock.advanceTimeBy(50)
      condition()
    }
    composeRule.waitForIdle()
  }

  /**
   * Lets the pages rest well past the delay, and every call that was made for it run. Not while the
   * gate holds a decode.
   */
  private fun rest() {
    repeat(3) {
      composeRule.mainClock.advanceTimeBy(SHARPER_DELAY_MILLIS * 3)
      composeRule.waitForIdle()
      runBlocking(SharperDispatcher) {}
    }
    composeRule.waitForIdle()
  }

  private fun viewer() = composeRule.onNodeWithTag(READER_TAG)

  private fun doubleTap(session: FakeReader, answer: ReaderDoubleTap) {
    session.doubleTapAnswer = answer
    val before = session.fractions.size
    viewer().performTouchInput { doubleClick(center) }
    until { session.fractions.size > before }
  }

  private fun bounds(index: Int) =
    composeRule.onNodeWithTag(pageTag(index)).fetchSemanticsNode().boundsInRoot

  /** The color of the middle of page `index` as its strips draw it at its layout size. */
  private fun FakeReader.drawn(index: Int): Int {
    val page = uploaded.getValue((index + 1).toULong())
    val target = ImageBitmap(page.width, page.height)
    val size = Size(page.width.toFloat(), page.height.toFloat())
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(target), size) {
      with(page) { draw(null) }
    }
    val pixel = IntArray(1)
    target.readPixels(pixel, startX = page.width - 1, startY = page.height - 1, 1, 1)
    return pixel[0]
  }

  @Test
  fun aPageZoomedPastItsPixelsIsAskedForOnceItHasRestedAndOnlyOnce() {
    val session = show(reader(PORTRAIT))
    rest()
    assertEquals(emptyList(), session.asked())

    composeRule.mainClock.autoAdvance = false
    session.doubleTapAnswer = ReaderDoubleTap.ZOOM_IN
    viewer().performTouchInput { doubleClick(center) }
    composeRule.mainClock.advanceTimeBy(SHARPER_DELAY_MILLIS / 2)
    runBlocking(SharperDispatcher) {}
    assertEquals(emptyList(), session.asked())
    composeRule.mainClock.autoAdvance = true

    rest()
    assertEquals(listOf("sharper 0 1"), session.asked())
    assertNotNull(session.strips(0))
    assertEquals(SHARPER_COLOR.toInt(), session.drawn(0))

    doubleTap(session, ReaderDoubleTap.RESET_ZOOM)
    rest()
    assertNotNull(session.strips(0))
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    rest()
    assertEquals(1, session.asked().size)
  }

  @Test
  fun aPortraitPageAtRestIsNotAskedForUnderAnyScaleType() {
    // The pixels Rust gives are no fewer than the widest of these scale types draws.
    val session = show(reader(LargePage(1340, 1787, PageSize(1500u, 2000u))))
    for (scale in listOf(1, 2, 3, 4, 6)) {
      val settings = settingsView().copy(imageScaleType = scale)
      session.state.value = session.state.value!!.copy(settings = settings)
      composeRule.waitForIdle()
      rest()
      assertEquals(emptyList(), session.asked(), "scale type $scale")
    }
  }

  @Test
  fun aPinchAsksForNothingUntilTheFingersStopMovingThePage() {
    val session = show(reader(PORTRAIT))
    viewer().performTouchInput {
      down(0, center - Offset(100f, 0f))
      down(1, center + Offset(100f, 0f))
      for (step in 1..5) {
        updatePointerBy(0, Offset(-40f, 0f))
        updatePointerBy(1, Offset(40f, 0f))
        move()
      }
    }
    rest()
    assertEquals(emptyList(), session.asked())
    viewer().performTouchInput {
      up(0)
      up(1)
    }
    rest()
    assertEquals(listOf("sharper 0 1"), session.asked())
  }

  @Test
  fun aScrollingColumnAsksForNothingUntilItStops() {
    val session = show(reader(SQUARE, SQUARE, SQUARE, SQUARE, mode = ReaderMode.WEBTOON))
    composeRule.mainClock.autoAdvance = false
    viewer().performTouchInput {
      down(center)
      moveBy(Offset(0f, -100f))
      moveBy(Offset(0f, -100f))
    }
    composeRule.mainClock.autoAdvance = true
    rest()
    assertEquals(emptyList(), session.asked())
    viewer().performTouchInput { up() }
    rest()
    assertTrue(session.asked().isNotEmpty())
  }

  @Test
  fun aColumnScrolledBackAndForthAsksForEachPageOnce() {
    val session = show(reader(SQUARE, SQUARE, SQUARE, SQUARE, mode = ReaderMode.WEBTOON))
    rest()
    // The two pages that cover the screen; the third barely shows.
    assertEquals(listOf("sharper 0 1", "sharper 1 2"), session.asked().sorted())
    repeat(3) {
      for (distance in listOf(-100f, 100f)) {
        viewer().performTouchInput {
          down(center)
          moveBy(Offset(0f, distance))
          advanceEventTime(500)
          move()
          up()
        }
        rest()
      }
    }
    assertEquals(2, session.asked().size)
    assertNotNull(session.strips(0))
    assertNotNull(session.strips(1))
    assertNull(session.strips(2))
  }

  @Test
  fun theTwoPagesThatCoverMostOfTheScreenHoldTheStrips() {
    val strip = LargePage(300, 50, PageSize(3000u, 500u))
    val session = show(reader(strip, SQUARE, SQUARE, mode = ReaderMode.WEBTOON))
    rest()
    assertEquals(listOf("sharper 1 2", "sharper 2 3"), session.asked().sorted())
    assertNull(session.strips(0))
  }

  @Test
  fun aPageThatCoversMuchMoreTakesThePlaceOfOneThatBarelyShows() {
    val session = show(reader(SQUARE, SQUARE, SQUARE, SQUARE, mode = ReaderMode.WEBTOON))
    rest()
    assertNotNull(session.strips(0))
    viewer().performTouchInput {
      down(center)
      moveBy(Offset(0f, -700f))
      advanceEventTime(500)
      move()
      up()
    }
    rest()
    assertEquals("sharper 2 3", session.asked().last())
    assertNull(session.strips(0))
    assertNotNull(session.strips(1))
    assertNotNull(session.strips(2))
  }

  @Test
  fun aRefusedPageIsNotAskedForAgainUntilItIsVisitedAgain() {
    val session = reader(PORTRAIT, PORTRAIT)
    session.sharperImage = null
    show(session)
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    rest()
    doubleTap(session, ReaderDoubleTap.RESET_ZOOM)
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    rest()
    assertEquals(listOf("sharper 0 1"), session.asked())

    session.move(ReaderMove.To(1u))
    rest()
    session.move(ReaderMove.To(0u))
    rest()
    assertEquals(listOf("sharper 0 1", "sharper 0 1"), session.asked())
  }

  @Test
  fun theStripsAreGivenUpWhenAnotherPageSettlesAndWhenTheReaderLeaves() {
    val session = reader(PORTRAIT, PORTRAIT)
    var open by mutableStateOf(true)
    composeRule.show {
      if (open) ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {})
    }
    composeRule.waitForIdle()
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    rest()
    assertNotNull(session.strips(0))
    session.move(ReaderMove.To(1u))
    rest()
    assertNull(session.strips(0))

    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    rest()
    assertNotNull(session.strips(1))
    open = false
    composeRule.waitForIdle()
    assertNull(session.strips(1))
    assertTrue("forget-sharper" !in session.calls)
  }

  @Test
  fun aDecodeForAPageThatAnotherOneSettledOverIsEndedAndDropped() {
    val session = reader(PORTRAIT, PORTRAIT)
    session.sharperGate = gate
    show(session)
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    until { session.asked().isNotEmpty() }
    session.move(ReaderMove.To(1u))
    until { "forget-sharper" in session.calls }
    gate.countDown()
    rest()
    assertNull(session.strips(0))

    session.sharperGate = null
    session.move(ReaderMove.To(0u))
    rest()
    assertNotNull(session.strips(0))
  }

  @Test
  fun leavingTheReaderEndsTheDecodeThatRuns() {
    val session = reader(PORTRAIT)
    session.sharperGate = gate
    var open by mutableStateOf(true)
    composeRule.show {
      if (open) ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {})
    }
    composeRule.waitForIdle()
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    until { session.asked().isNotEmpty() }
    open = false
    composeRule.waitForIdle()
    assertEquals(1, session.calls.count { it == "forget-sharper" })
    gate.countDown()
    rest()
    assertNull(session.strips(0))
  }

  /**
   * How far the shown page of the pager is zoomed and how far it reaches over both sides of the
   * screen, as the viewer tells them to Rust.
   */
  private fun zoomAndPlace(session: FakeReader): List<Float?> {
    val taps = session.taps.size
    viewer().performTouchInput { click(center) }
    until { session.taps.size > taps }
    doubleTap(session, ReaderDoubleTap.IGNORE)
    return session.taps.last().drop(2) + session.fractions.last()
  }

  @Test
  fun theStripsThatArriveLeaveThePagersZoomAndPlace() {
    val session = reader(PORTRAIT)
    session.sharperGate = gate
    show(session)
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    until { session.asked().isNotEmpty() }
    val before = zoomAndPlace(session)
    gate.countDown()
    until { session.strips(0) != null }
    assertEquals(before, zoomAndPlace(session))
  }

  /** The column's zoom is over its items, so their bounds tell its zoom, place and height. */
  @Test
  fun theStripsThatArriveLeaveTheColumnsZoomAndItemHeight() {
    val session = reader(PORTRAIT, PORTRAIT, mode = ReaderMode.WEBTOON)
    session.sharperGate = gate
    show(session)
    doubleTap(session, ReaderDoubleTap.ZOOM_IN)
    until { session.asked().isNotEmpty() }
    val before = bounds(0) to bounds(1)
    gate.countDown()
    until { session.strips(0) != null }
    assertEquals(before, bounds(0) to bounds(1))
  }

  private fun indicators() =
    composeRule
      .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo))
      .fetchSemanticsNodes()
      .size

  @Test
  fun aPagerPageBesideTheShownOneStartsItsSpinnerDelayOnceItShows() {
    val pages = listOf(readyPage(0), ReaderPage(1u, PageState.Wait, null))
    val session = show(FakeReader(readerSnapshot(reading(pages))))
    until { "visible 1" in session.calls }
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS * 4)
    composeRule.waitForIdle()
    assertEquals(0, indicators())
    composeRule.mainClock.autoAdvance = false
    viewer().performTouchInput {
      down(center)
      moveBy(Offset(400f, 0f))
    }
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS / 2)
    assertEquals(0, indicators())
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS)
    assertEquals(1, indicators())
  }

  @Test
  fun aPageThatIsBeingDecodedWaitsLikeAnyOtherBeforeItsSpinnerShows() {
    composeRule.mainClock.autoAdvance = false
    val page = ReaderPage(0u, PageState.Loading(1f), null)
    val session = FakeReader(readerSnapshot(reading(listOf(page))))
    composeRule.show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS / 2)
    assertEquals(0, indicators())
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS)
    assertEquals(1, indicators())
  }

  @Test
  fun theViewerTellsItsSizeBeforeItAsksForAPageAndAgainWhenItChanges() {
    val session = reader(PORTRAIT)
    var width by mutableStateOf(300.dp)
    composeRule.show {
      Box(Modifier.size(width, 600.dp)) {
        ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {})
      }
    }
    until { "visible 0" in session.calls }
    assertEquals("viewport 600 1200", session.calls.first())
    width = 200.dp
    composeRule.waitForIdle()
    assertEquals("viewport 400 1200", session.calls.last { it.startsWith("viewport") })
  }

  @Test
  fun theViewerTellsItsSizeWhileThePagesOpen() {
    val session = show(FakeReader(readerSnapshot(ReaderBody.Opening)))
    assertEquals(listOf("viewport 822 1782"), session.calls.filter { it.startsWith("viewport") })
  }
}
