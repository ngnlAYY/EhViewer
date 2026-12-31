package moe.tarsin.ehviewer.rust.ui.reader

import android.content.res.Configuration
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipe
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.Density
import androidx.core.view.WindowCompat
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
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
import uniffi.ehviewer.PageSize
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderDialog
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsPage

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
@OptIn(ExperimentalFoundationApi::class)
class ReaderScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")

  private fun show(session: FakeReader): FakeReader {
    composeRule.show { ReaderScreen(session.view, labels, onBack = { session.calls += "back" }) }
    return session
  }

  private fun until(condition: () -> Boolean) {
    composeRule.waitUntil(TIMEOUT) {
      composeRule.mainClock.advanceTimeBy(50)
      condition()
    }
    composeRule.waitForIdle()
  }

  private fun FakeReader.has(call: String) = until { call in calls }

  private fun drawn(index: Int) = until {
    composeRule.onAllNodesWithTag(pageTag(index)).fetchSemanticsNodes().isNotEmpty()
  }

  private fun tag(tag: String) = composeRule.onNodeWithTag(tag)

  private fun progress(tag: String, value: Float) =
    tag(tag).performSemanticsAction(SemanticsActions.SetProgress) { it(value) }

  @Test
  fun theOpeningBodyShowsASpinner() {
    show(FakeReader(readerSnapshot(ReaderBody.Opening)))
    tag(READER_OPENING_TAG).assertIsDisplayed()
  }

  @Test
  fun aFailedBodyShowsWhy() {
    show(FakeReader(readerSnapshot(ReaderBody.Failed("/a/b.cbz (No such file)"))))
    tag(READER_FAILURE_TAG).assertIsDisplayed()
    composeRule.onNodeWithText("/a/b.cbz (No such file)").assertIsDisplayed()
  }

  @Test
  fun aLockedArchiveAsksForItsPasswordAndSendsIt() {
    val session =
      show(FakeReader(readerSnapshot(ReaderBody.Locked, ReaderDialog.Password(null, false))))
    composeRule.onNodeWithText("Archive need password").assertIsDisplayed()
    tag(PASSWORD_FIELD_TAG).performTextInput("secret")
    tag(PASSWORD_CONFIRM_TAG).performClick()
    session.has("password secret")
  }

  @Test
  fun aRejectedPasswordShowsItsReason() {
    show(
      FakeReader(
        readerSnapshot(ReaderBody.Locked, ReaderDialog.Password("Password is wrong", false))
      )
    )
    composeRule.onNodeWithText("Password is wrong").assertIsDisplayed()
  }

  @Test
  fun aBusyPasswordDialogIgnoresTheButton() {
    val session =
      show(FakeReader(readerSnapshot(ReaderBody.Locked, ReaderDialog.Password(null, true))))
    tag(PASSWORD_CONFIRM_TAG).performClick()
    assertTrue(session.calls.none { it.startsWith("password ") })
  }

  @Test
  fun leavingThePasswordDialogLeavesTheReader() {
    val session =
      show(FakeReader(readerSnapshot(ReaderBody.Locked, ReaderDialog.Password(null, false))))
    Espresso.pressBack()
    session.has("password-dismissed")
  }

  @Test
  fun theShownPagesAreRequestedFromRust() {
    val session = show(FakeReader())
    session.has("image 0")
    composeRule.onNodeWithText("1 / 3").assertIsDisplayed()
    tag(READER_TAG).assertIsDisplayed()
  }

  @Test
  fun theMouseWheelTurnsThePager() {
    val session = show(FakeReader())
    drawn(0)
    tag(READER_TAG).performMouseInput { scroll(1f) }
    session.has("wheel true")
    tag(READER_TAG).performMouseInput { scroll(-1f) }
    session.has("wheel false")
  }

  @Test
  fun anAnimatedPageFetchesItsNextFrame() {
    val pages =
      listOf(
        ReaderPage(0u, ready(7u, frameMillis = listOf(100u, 100u)), PageSize(300u, 400u)),
        readyPage(1),
        readyPage(2),
      )
    val session = show(FakeReader(readerSnapshot(reading(pages, slider = 1))))
    drawn(0)
    session.has("frame 0 7 1")
    assertTrue(session.calls.none { it.startsWith("frame 1 ") })
  }

  @Test
  fun aPageIsRequestedAsItEntersTheViewerWhateverItsStateAndAFailedPageRetries() {
    val pages =
      listOf(
        ReaderPage(0u, PageState.Wait, null),
        ReaderPage(1u, PageState.Loading(0.4f), null),
        ReaderPage(2u, PageState.Failed("The image couldn't be loaded"), null),
      )
    val session = show(FakeReader(readerSnapshot(reading(pages, slider = 1))))
    session.has("visible 0")
    session.has("visible 1")
    assertTrue("visible 2" !in session.calls)
    session.move(ReaderMove.To(2u))
    session.has("shown 2")
    session.has("visible 2")
    session.has("released 0")
    composeRule.onNodeWithText("The image couldn't be loaded").assertIsDisplayed()
    composeRule.onNodeWithText("Retry").performClick()
    session.has("retry 2 false")
  }

  @Test
  fun aPageThatFallsBackToWaitingGivesItsImageBackAndIsRequestedAgain() {
    val session = show(FakeReader())
    drawn(0)
    assertEquals(1, session.calls.count { it == "visible 0" })
    session.update { reading ->
      reading.copy(
        pages = reading.pages.map { if (it.index == 0u) it.copy(state = PageState.Wait) else it }
      )
    }
    session.has("image-released 0 1")
    until { session.calls.count { it == "visible 0" } == 2 }
    assertTrue("released 0" !in session.calls)
  }

  @Test
  fun anImageThatComesBackIsDrawnFromTheBitmapThePageKept() {
    val session = show(FakeReader())
    drawn(0)
    assertEquals(1, session.calls.count { it == "image 0" })

    session.update { reading ->
      reading.copy(
        pages = reading.pages.map { if (it.index == 0u) it.copy(state = PageState.Wait) else it }
      )
    }
    session.has("image-released 0 1")

    session.update { reading ->
      reading.copy(
        pages =
          reading.pages.map {
            if (it.index == 0u) {
              it.copy(state = ready(1u))
            } else {
              it
            }
          }
      )
    }
    drawn(0)
    composeRule.waitForIdle()

    assertEquals(1, session.calls.count { it == "image 0" })
    assertEquals(2, session.calls.count { it == "pin 0 1" })
  }

  @Test
  fun aPageThePlatformKeepsIsDrawnWithoutAskingRustForItsPixels() {
    val session = FakeReader()
    session.uploaded[1uL] = solidImage(PageColors[0]).toPageBitmap()
    session.uploaded[9uL] = solidImage(PageColors[1]).toPageBitmap()
    show(session)
    drawn(0)
    // The page keeps drawing what it has while it waits, and takes the platform's new image.
    session.update { reading ->
      reading.copy(
        pages = reading.pages.map { if (it.index == 0u) it.copy(state = PageState.Wait) else it }
      )
    }
    until { session.calls.count { it == "visible 0" } == 2 }
    tag(pageTag(0)).assertExists()
    session.update { reading ->
      reading.copy(
        pages =
          reading.pages.map {
            if (it.index == 0u) it.copy(state = ready(9u)) else it
          }
      )
    }
    composeRule.waitForIdle()
    tag(pageTag(0)).assertExists()
    assertTrue(session.calls.none { it.startsWith("pin 0") || it == "image 0" })
    assertTrue(session.calls.none { it.startsWith("image-released 0") })
  }

  @Test
  fun aNewImageOfAPageGivesTheOldOneBackAndKeepsThePage() {
    val session = show(FakeReader())
    drawn(0)
    session.update { reading ->
      reading.copy(
        pages =
          reading.pages.map {
            if (it.index == 0u) it.copy(state = ready(9u)) else it
          }
      )
    }
    session.has("image-released 0 1")
    until { session.calls.count { it == "image 0" } == 2 }
    assertTrue("released 0" !in session.calls)
    assertEquals(1, session.calls.count { it == "visible 0" })
  }

  @Test
  fun aReaderThatLeavesGivesItsImagesBackFirstAndAsksNothingAfter() {
    val session = FakeReader()
    var open by mutableStateOf(true)
    composeRule.show {
      if (open) {
        DisposableEffect(session) { onDispose { session.calls += "closed" } }
        ReaderScreen(session.view, labels, onBack = { session.calls += "back" })
      }
    }
    drawn(0)
    composeRule.runOnIdle { open = false }
    composeRule.waitForIdle()
    composeRule.mainClock.advanceTimeBy(50)
    composeRule.waitForIdle()
    assertTrue("image-released 0 1" in session.calls)
    assertTrue("released 0" in session.calls)
    assertEquals("closed", session.calls.last())
  }

  @Test
  fun theWebtoonLaysOutAPageWithoutItsImageAtTheSizeOfItsLastOne() {
    val pages = List(20) { ReaderPage(it.toUInt(), PageState.Wait, PageSize(300u, 100u)) }
    val session = show(FakeReader(readerSnapshot(reading(pages, mode = ReaderMode.WEBTOON))))
    session.has("visible 6")
  }

  @Test
  fun aTapGoesToRustAsFractionsOfTheViewer() {
    val session = show(FakeReader())
    session.has("image 0")
    tag(READER_TAG).performTouchInput { click(Offset(width * 0.25f, height * 0.5f)) }
    until { session.taps.isNotEmpty() }
    assertEquals(0.25f, session.taps.single()[0]!!, 0.02f)
    assertEquals(0.5f, session.taps.single()[1]!!, 0.02f)
  }

  @Test
  fun aDoubleTapAsksRustWhatToDo() {
    val session = FakeReader()
    session.doubleTapAnswer = ReaderDoubleTap.ZOOM_IN
    show(session)
    drawn(0)
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.size == 1 }
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.size == 2 }
    assertTrue(session.fractions[1]!! > 0f)
  }

  @Test
  fun aDragTurnsThePage() {
    val session = show(FakeReader())
    session.has("image 0")
    tag(READER_TAG).performTouchInput { swipeRight() }
    session.has("shown 1")
    tag(READER_TAG).performTouchInput { swipeLeft() }
    session.has("shown 0")
  }

  @Test
  fun aPageTurnsAgainAfterThePagerCameBackToIt() {
    val session = show(FakeReader())
    session.has("image 0")
    tag(READER_TAG).performTouchInput { swipeRight() }
    session.has("shown 1")
    tag(READER_TAG).performTouchInput { swipeLeft() }
    session.has("shown 0")
    val turns = session.calls.count { it == "shown 1" }
    tag(READER_TAG).performTouchInput { swipeRight() }
    until { session.calls.count { it == "shown 1" } > turns }
  }

  @Test
  fun aLongTapOpensThePageActionsAndAnActionRunsAndCloses() {
    val session = show(FakeReader())
    session.has("image 0")
    tag(READER_TAG).performTouchInput { longClick(center) }
    session.has("press 0")
    tag(pageActionTag("share")).performClick()
    session.has("share 0")
    session.has("dismiss-dialog")
  }

  @Test
  fun everyPageActionGoesToRust() {
    val actions =
      listOf(
        "refresh" to "retry 1 false",
        "original" to "retry 1 true",
        "share" to "share 1",
        "copy" to "copy 1",
        "save" to "save 1",
        "save-to" to "save-to 1",
      )
    val session = show(FakeReader(readerSnapshot()))
    for ((name, call) in actions) {
      session.state.value = readerSnapshot(dialog = ReaderDialog.Page(1u))
      composeRule.waitForIdle()
      tag(pageActionTag(name)).performClick()
      session.has(call)
    }
  }

  @Test
  fun theBarsShowTheTitleTheSliderAndTheButtons() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    tag(READER_TOP_BAR_TAG).assertIsDisplayed()
    composeRule.onNodeWithText("Reader").assertIsDisplayed()
    tag(READER_BOTTOM_BAR_TAG).assertIsDisplayed()
    tag(READER_SLIDER_TAG).assertIsDisplayed()
    tag(READER_CROP_TAG).performClick()
    session.has("flag CROP_BORDERS true")
    tag(READER_CROP_TAG).performClick()
    session.has("flag CROP_BORDERS false")
  }

  @Test
  fun switchingBetweenThePagerAndTheWebtoonKeepsTheBars() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    session.has("image 0")
    session.update { it.copy(mode = ReaderMode.WEBTOON) }
    composeRule.waitForIdle()
    session.update { it.copy(mode = ReaderMode.RIGHT_TO_LEFT) }
    composeRule.waitForIdle()
    assertTrue(session.calls.none { it.startsWith("shown") || it == "tap" })
    tag(READER_TOP_BAR_TAG).assertIsDisplayed()
  }

  @Test
  fun theBackButtonLeavesAndTheSettingsButtonOpensTheSheet() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    tag(READER_BACK_TAG).performClick()
    session.has("back")
    tag(READER_SETTINGS_TAG).performClick()
    session.has("open-settings")
    tag(settingsTabTag(0)).assertIsDisplayed()
  }

  @Test
  fun theBarMenusPickTheReadingModeAndTheOrientation() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    composeRule.onNodeWithContentDescription("Reading mode").performClick()
    composeRule.onNodeWithText("Webtoon").performClick()
    session.has("choice READING_MODE 4")
    composeRule.onNodeWithContentDescription("Default rotation type").performClick()
    composeRule.onNodeWithText("Landscape").performClick()
    session.has("choice ORIENTATION 3")
  }

  @Test
  fun everyModeAndOrientationHasItsIconInTheBar() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    for (mode in 0..5) {
      for (orientation in 0..6) {
        val settings = settingsView().copy(readingMode = mode, orientation = orientation)
        session.state.value = readerSnapshot(reading(bars = true), settings = settings)
        composeRule.waitForIdle()
        tag(READER_BOTTOM_BAR_TAG).assertIsDisplayed()
      }
    }
  }

  @Test
  fun theSliderMovesThePager() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    progress(READER_SLIDER_TAG, 3f)
    session.has("slider 3")
    session.has("shown 2")
  }

  /** Whether a drag of the slider over a gallery of [pages] pages ticks at the pages it passes. */
  private fun ticks(pages: Int): Boolean {
    val felt = mutableListOf<HapticFeedbackType>()
    val recorder =
      object : HapticFeedback {
        override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
          felt += hapticFeedbackType
        }
      }
    val session = FakeReader(readerSnapshot(reading(List(pages) { readyPage(it) }, bars = true)))
    composeRule.show {
      CompositionLocalProvider(LocalHapticFeedback provides recorder) {
        ReaderScreen(session.view, labels, onBack = {})
      }
    }
    val slider = tag(READER_SLIDER_TAG)
    slider.performTouchInput {
      down(Offset(width * 0.25f, centerY))
      moveBy(Offset(width * 0.1f, 0f))
    }
    composeRule.waitForIdle()
    slider.performTouchInput { moveBy(Offset(width * 0.4f, 0f)) }
    composeRule.waitForIdle()
    slider.performTouchInput { up() }
    composeRule.waitForIdle()
    assertTrue(session.calls.any { it.startsWith("slider ") })
    return HapticFeedbackType.SegmentFrequentTick in felt
  }

  @Test fun theSliderTicksWhileTheWindowHasRoomForItsStops() = assertTrue(ticks(pages = 20))

  @Test
  fun aSliderWithMoreStopsThanTheWindowHasRoomForDoesNotTick() = assertFalse(ticks(pages = 50))

  @Test
  fun theViewersMovesAreCarriedOut() {
    val session = show(FakeReader())
    session.has("image 0")
    session.move(ReaderMove.To(2u))
    session.has("shown 2")
    session.move(ReaderMove.Pan(right = true))
    session.move(ReaderMove.Pan(right = false))
    session.move(ReaderMove.To(99u))
    composeRule.waitForIdle()
  }

  @Test
  fun withoutTransitionsThePagerJumps() {
    val session =
      show(FakeReader(readerSnapshot(settings = settingsView().copy(pageTransitions = false))))
    session.has("image 0")
    session.move(ReaderMove.To(1u))
    session.has("shown 1")
  }

  @Test
  fun theNavigationOverlayNamesTheZones() {
    show(FakeReader(readerSnapshot(reading(overlay = true))))
    tag(NAVIGATION_OVERLAY_TAG).assertIsDisplayed()
    composeRule.onNodeWithText("Left").assertIsDisplayed()
    composeRule.onNodeWithText("Right").assertIsDisplayed()
  }

  @Test
  fun theKeysGoToRust() {
    val session = FakeReader()
    session.keyAnswer = true
    show(session)
    composeRule.onRoot().performKeyInput { pressKey(Key.PageDown) }
    composeRule.onRoot().performKeyInput { pressKey(Key.DirectionUp) }
    composeRule.onRoot().performKeyInput { pressKey(Key.VolumeUp) }
    composeRule.onRoot().performKeyInput { pressKey(Key.VolumeDown) }
    composeRule.onRoot().performKeyInput { pressKey(Key.A) }
    composeRule.waitForIdle()
    assertTrue(session.calls.any { it.startsWith("key ") })
  }

  @Test
  fun aTouchEndingTellsRust() {
    val session = show(FakeReader())
    tag(READER_TAG).performTouchInput { click(center) }
    session.has("released-touch")
  }

  @Test
  fun aTouchOnTheBarsDoesNotTellRust() {
    val session = show(FakeReader(readerSnapshot(reading(bars = true))))
    tag(READER_SLIDER_TAG).performTouchInput { click(center) }
    composeRule.waitForIdle()
    val tapped = session.calls.count { it.startsWith("slider ") }
    // The swipe stays on the track: the padding around it lets a touch through to the pages.
    tag(READER_SLIDER_TAG).performTouchInput {
      swipe(Offset(width * 0.25f, centerY), Offset(width * 0.95f, centerY))
    }
    composeRule.waitForIdle()
    assertTrue(session.calls.count { it.startsWith("slider ") } > tapped)
    assertTrue("released-touch" !in session.calls)
  }

  @Test
  fun aDragOfTheViewerTellsRustBeforeItEnds() {
    val session = show(FakeReader())
    session.has("image 0")
    tag(READER_TAG).performTouchInput {
      down(center)
      moveBy(Offset(width * 0.2f, 0f))
      moveBy(Offset(width * 0.2f, 0f))
    }
    session.has("released-touch")
    tag(READER_TAG).performTouchInput { up() }
  }

  @Test
  fun theStatusBarIconsFollowTheBackgroundWithoutPages() {
    show(
      FakeReader(
        readerSnapshot(
          ReaderBody.Failed("/a/b.cbz (No such file)"),
          settings = settingsView().copy(readerTheme = 0),
        )
      )
    )
    val window = composeRule.activity.window
    assertTrue(
      WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightStatusBars
    )
  }

  private fun lightStatusBars(): Boolean {
    val window = composeRule.activity.window
    return WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightStatusBars
  }

  /** Changes the configuration as the system does for an activity that is not recreated. */
  @Suppress("DEPRECATION")
  private fun configure(change: Configuration.() -> Unit) {
    composeRule.runOnUiThread {
      val resources = composeRule.activity.resources
      val changed = Configuration(resources.configuration).apply(change)
      resources.updateConfiguration(changed, resources.displayMetrics)
      composeRule.activity.window.decorView.dispatchConfigurationChanged(changed)
    }
    composeRule.waitForIdle()
  }

  private fun night(mode: Int) = configure {
    uiMode = uiMode and Configuration.UI_MODE_NIGHT_MASK.inv() or mode
  }

  @Test
  fun theStatusBarIconsStayOverTheBackgroundAcrossAConfigurationChange() {
    // Edge to edge sets the theme's icons again at every configuration change.
    composeRule.runOnUiThread { composeRule.activity.enableEdgeToEdge() }
    show(FakeReader(readerSnapshot(ReaderBody.Failed("x"))))
    assertFalse(lightStatusBars())
    configure { orientation = Configuration.ORIENTATION_LANDSCAPE }
    assertFalse(lightStatusBars())
  }

  @Test
  fun leavingTheReaderGivesTheIconsOfTheThemeOfThatMoment() {
    composeRule.runOnUiThread { composeRule.activity.enableEdgeToEdge() }
    var reading by mutableStateOf(true)
    val session = FakeReader(readerSnapshot(ReaderBody.Failed("x")))
    composeRule.show { if (reading) ReaderScreen(session.view, labels, onBack = {}) }
    assertFalse(lightStatusBars())
    night(Configuration.UI_MODE_NIGHT_YES)
    reading = false
    composeRule.waitForIdle()
    assertFalse(lightStatusBars())
    night(Configuration.UI_MODE_NIGHT_NO)
    reading = true
    composeRule.waitForIdle()
    reading = false
    composeRule.waitForIdle()
    assertTrue(lightStatusBars())
  }

  @Test
  fun aNoticeIsDismissedAfterItShows() {
    val session =
      show(FakeReader(readerSnapshot(notice = "Image saved to Pictures/EhViewer/Reader - 1.png")))
    session.has("dismiss-notice")
  }

  @Test
  fun theWebtoonModeShowsThePagesInAColumn() {
    val session = show(FakeReader(readerSnapshot(reading(mode = ReaderMode.WEBTOON))))
    session.has("image 0")
    session.move(ReaderMove.Scroll(down = true))
    composeRule.waitForIdle()
    tag(READER_TAG).performTouchInput { click(Offset(width * 0.5f, height * 0.2f)) }
    until { session.taps.isNotEmpty() }
    tag(READER_TAG).performTouchInput { longClick(Offset(width * 0.5f, height * 0.2f)) }
    until { session.calls.any { it.startsWith("press") } }
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.isNotEmpty() }
  }

  // Compose composes nothing ahead of a scroll under Robolectric, so these hold what the window
  // keeps of the pages a scroll has shown, and the window's own distances.
  @Test
  fun theCacheWindowReachesOneScreenAheadAndBehind() {
    with(Density(1f)) {
      assertEquals(1000, ColumnCacheWindow.run { calculateAheadWindow(1000) })
      assertEquals(1000, ColumnCacheWindow.run { calculateBehindWindow(1000) })
    }
  }

  @Test
  fun aPageStartingAViewportBelowTheScreenStaysComposed() {
    // The third page starts seven eighths of a screen below the first screen.
    val session = column(1f, 0.875f, 0.5f, 0.5f, 0.5f)
    session.scroll(down = true, times = 2)
    session.has("visible 2")
    session.scroll(down = false, times = 2)
    // A page further down than the window reaches is given up, and the third one is not.
    session.has("released 3")
    assertFalse("released 2" in session.calls)
  }

  /** A column of ready pages of the given [heights], in heights of the screen. */
  private fun column(vararg heights: Float): FakeReader {
    // The size of the screen of COMPACT in pixels.
    val pages = heights.mapIndexed { index, height ->
      readyPage(index, 822, (height * 1782).toInt())
    }
    val session = FakeReader(readerSnapshot(reading(pages, mode = ReaderMode.WEBTOON)))
    for (index in pages.indices) {
      session.images[index] = solidImage(0xFF336699u, 8, 8)
    }
    show(session)
    session.has("visible 0")
    return session
  }

  /** Taps of [down] that each scroll three quarters of the screen. */
  private fun FakeReader.scroll(down: Boolean, times: Int) =
    repeat(times) {
      move(ReaderMove.Scroll(down))
      composeRule.waitForIdle()
    }

  @Test
  fun theVerticalPagerTurnsWithAVerticalDrag() {
    val session = show(FakeReader(readerSnapshot(reading(mode = ReaderMode.VERTICAL))))
    session.has("image 0")
    tag(READER_TAG).performTouchInput { swipeUp() }
    session.has("shown 1")
  }

  @Test
  fun everyScaleTypeAndZoomStartDrawsThePage() {
    val session = show(FakeReader())
    for (scale in 1..6) {
      for (start in 1..4) {
        session.state.value =
          readerSnapshot(settings = settingsView().copy(imageScaleType = scale, zoomStart = start))
        composeRule.waitForIdle()
      }
    }
  }

  @Test
  fun aTallPageIsDrawnInStrips() {
    val session = FakeReader(readerSnapshot(reading(listOf(readyPage(0, 300, 9000)))))
    session.images[0] = solidImage(0xFF2E7D32u, 300, 9000)
    show(session)
    session.has("image 0")
  }

  @Test
  fun everyReaderThemeHasItsBackground() {
    val session = show(FakeReader(readerSnapshot(ReaderBody.Opening)))
    for (theme in 0..3) {
      val settings = settingsView().copy(readerTheme = theme)
      session.state.value = readerSnapshot(ReaderBody.Opening, settings = settings)
      composeRule.waitForIdle()
      tag(READER_OPENING_TAG).assertIsDisplayed()
    }
  }

  @Test
  fun theColorEffectsReachThePages() {
    val settings = settingsView().copy(grayScale = true, invertedColors = true)
    val session = show(FakeReader(readerSnapshot(settings = settings)))
    session.has("image 0")
    for (blend in uniffi.ehviewer.OverlayBlend.entries) {
      session.update {
        it.copy(dimming = -50, color = uniffi.ehviewer.OverlayColor(0x80C02000u, blend))
      }
      composeRule.waitForIdle()
    }
  }

  @Test
  fun fullscreenWithAndWithoutTheCutout() {
    val session = show(FakeReader())
    for (cutout in listOf(true, false)) {
      val settings = settingsView().copy(fullscreen = true, cutoutShort = cutout)
      session.state.value = readerSnapshot(settings = settings)
      composeRule.waitForIdle()
    }
  }

  @Test
  fun theModeModelsSettingsSheetSendsEveryChange() {
    val session =
      show(FakeReader(readerSnapshot(dialog = ReaderDialog.Settings(ReaderSettingsPage.MODE))))
    session.state.value = readerSnapshot(dialog = ReaderDialog.Settings(ReaderSettingsPage.MODE))
    tag(settingTag("landscape-zoom")).performClick()
    session.has("flag LANDSCAPE_ZOOM false")
    val spinners =
      listOf(
        Triple("reading-mode", "Webtoon", "choice READING_MODE 4"),
        Triple("orientation", "Portrait", "choice ORIENTATION 2"),
        Triple("pager-nav", "Edge", "choice PAGER_NAV 3"),
        Triple("scale-type", "Fit width", "choice IMAGE_SCALE_TYPE 3"),
        Triple("zoom-start", "Right", "choice ZOOM_START 3"),
      )
    for ((name, label, call) in spinners) {
      tag(settingTag(name)).performClick()
      composeRule.onNodeWithText(label).performClick()
      session.has(call)
    }
    tag(settingTag("crop-borders")).performClick()
    session.has("flag CROP_BORDERS true")
    tag(settingTag("navigate-pan")).performClick()
  }

  @Test
  fun theGeneralSettingsAreSwitchesAndTheThemeChoice() {
    val session =
      show(FakeReader(readerSnapshot(dialog = ReaderDialog.Settings(ReaderSettingsPage.GENERAL))))
    tag(settingsTabTag(1)).performClick()
    tag(settingTag("reader-theme")).performClick()
    composeRule.onNodeWithText("White").performClick()
    session.has("choice READER_THEME 0")
    for (name in
      listOf(
        "page-number",
        "seekbar",
        "double-tap",
        "fullscreen",
        "keep-screen-on",
        "long-tap",
        "page-transitions",
        "volume-keys",
      )) {
      tag(settingTag(name)).performClick()
    }
    session.has("flag VOLUME_KEYS true")
    tag(settingTag("volume-keys-inverted")).performClick()
    session.has("flag VOLUME_KEYS_INVERTED true")
  }

  @Test
  fun theColorFilterPageSlidesItsValues() {
    val settings =
      settingsView()
        .copy(customBrightness = true, colorFilter = true, colorFilterValue = 0x80102030u)
    val session =
      show(
        FakeReader(
          readerSnapshot(
            dialog = ReaderDialog.Settings(ReaderSettingsPage.COLOR_FILTER),
            settings = settings,
          )
        )
      )
    progress(settingTag("brightness"), -20f)
    session.has("choice BRIGHTNESS_VALUE -20")
    progress(settingTag("red"), 255f)
    progress(settingTag("green"), 0f)
    progress(settingTag("blue"), 1f)
    progress(settingTag("alpha"), 2f)
    tag(settingTag("color-filter-mode")).performClick()
    composeRule.onNodeWithText("Screen").performClick()
    session.has("choice COLOR_FILTER_MODE 2")
    for (name in listOf("custom-brightness", "color-filter", "gray-scale", "inverted-colors")) {
      tag(settingTag(name)).performClick()
    }
    session.has("flag INVERTED_COLORS true")
  }

  @Test
  fun everyZoneHasItsName() {
    val zones =
      uniffi.ehviewer.NavZone.entries.mapIndexed { at, zone ->
        uniffi.ehviewer.NavRegion(zone, at * 0.25f, 0f, at * 0.25f + 0.25f, 1f)
      }
    show(FakeReader(readerSnapshot(reading(overlay = true).copy(regions = zones))))
    for (name in listOf("Prev", "Next", "Left", "Right")) {
      composeRule.onNodeWithText(name).assertIsDisplayed()
    }
    composeRule.capture("reader", "zones_all")
  }

  @Test
  fun everyBlendModeOfTheColorOverlayDraws() {
    val session = show(FakeReader())
    session.has("image 0")
    for (blend in uniffi.ehviewer.OverlayBlend.entries) {
      session.update {
        it.copy(dimming = -50, color = uniffi.ehviewer.OverlayColor(0x80C02000u, blend))
      }
      composeRule.waitForIdle()
      composeRule.capture("reader", "overlay_" + blend.name.lowercase())
    }
  }

  @Test
  fun aWidePageZoomsToFillTheHeightAfterAMoment() {
    val session = FakeReader(readerSnapshot(reading(listOf(readyPage(0, 400, 300)))))
    session.images[0] = solidImage(0xFF888888u, 400, 300)
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    show(session)
    drawn(0)
    composeRule.mainClock.advanceTimeBy(700)
    composeRule.waitForIdle()
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.isNotEmpty() }
    assertTrue(session.fractions[0]!! > 0f)
  }

  @Test
  fun theWebtoonZoomsInAndResets() {
    val session = FakeReader(readerSnapshot(reading(mode = ReaderMode.WEBTOON)))
    session.doubleTapAnswer = ReaderDoubleTap.ZOOM_IN
    show(session)
    session.has("image 0")
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.size == 1 }
    session.doubleTapAnswer = ReaderDoubleTap.RESET_ZOOM
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    until { session.fractions.size == 2 }
    assertTrue(session.fractions[1]!! > 0f)
  }

  @Test
  fun theWebtoonSettingsHaveTheirOwnTapZonesAndPadding() {
    val session =
      show(
        FakeReader(
          readerSnapshot(
            reading(mode = ReaderMode.WEBTOON),
            ReaderDialog.Settings(ReaderSettingsPage.MODE),
          )
        )
      )
    val spinners =
      listOf(
        Triple("webtoon-nav", "Edge", "choice WEBTOON_NAV 3"),
        Triple("webtoon-nav-inverted", "Vertical", "choice WEBTOON_NAV_INVERTED 2"),
        Triple("side-padding", "10%", "choice WEBTOON_SIDE_PADDING 10"),
      )
    for ((name, label, call) in spinners) {
      tag(settingTag(name)).performClick()
      composeRule.onNodeWithText(label).performClick()
      session.has(call)
    }
    tag(settingTag("crop-borders")).performClick()
    session.has("flag CROP_BORDERS true")
  }

  @Test
  fun zoomedWebtoonScrollsCleanlyToBothEnds() {
    val session =
      FakeReader(
        readerSnapshot(
          reading(
            pages = List(5) { readyPage(it, 400, 800) },
            mode = ReaderMode.WEBTOON,
          )
        )
      )
    session.doubleTapAnswer = ReaderDoubleTap.ZOOM_IN
    show(session)
    drawn(0)
    tag(READER_TAG).performTouchInput { doubleClick(center) }
    composeRule.waitForIdle()
    repeat(4) {
      tag(READER_TAG).performTouchInput { swipeUp() }
      composeRule.waitForIdle()
    }
    session.has("shown 4")
    repeat(4) {
      tag(READER_TAG).performTouchInput { swipeDown() }
      composeRule.waitForIdle()
    }
    session.has("shown 0")
  }

  @Test
  fun brightnessSliderRoundsToIntAndColorSlidersStoreAsTheyAreDragged() {
    val settings =
      settingsView()
        .copy(customBrightness = true, colorFilter = true, colorFilterValue = 0x80102030u)
    val session =
      show(
        FakeReader(
          readerSnapshot(
            dialog = ReaderDialog.Settings(ReaderSettingsPage.COLOR_FILTER),
            settings = settings,
          )
        )
      )
    progress(settingTag("brightness"), 12.6f)
    session.has("choice BRIGHTNESS_VALUE 13")
    progress(settingTag("brightness"), 12.4f)
    session.has("choice BRIGHTNESS_VALUE 12")

    session.calls.clear()
    tag(settingTag("red")).performTouchInput {
      down(center)
      moveBy(Offset(40f, 0f))
    }
    composeRule.waitForIdle()
    assertTrue(session.calls.any { it.startsWith("choice COLOR_FILTER_VALUE") })
    // Only the dragged channel changes.
    val color = session.state.value!!.settings.colorFilterValue
    assertEquals(0x80002030u, color and 0xFF00FFFFu)
    assertTrue(color != 0x80102030u)
    tag(settingTag("red")).performTouchInput { up() }
  }

  private fun indicators(): Int =
    composeRule
      .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo))
      .fetchSemanticsNodes()
      .size

  @Test
  fun aPageThatWaitsShowsItsSpinnerOnlyOnceItHasWaitedAWhile() {
    composeRule.mainClock.autoAdvance = false
    show(FakeReader(readerSnapshot(reading(listOf(ReaderPage(0u, PageState.Wait, null))))))
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS / 2)
    assertEquals(0, indicators())
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS)
    assertEquals(1, indicators())
  }

  @Test
  fun aPageThatDownloadsShowsItsProgressAtOnce() {
    composeRule.mainClock.autoAdvance = false
    val page = ReaderPage(0u, PageState.Loading(0.4f), null)
    show(FakeReader(readerSnapshot(reading(listOf(page)))))
    composeRule.mainClock.advanceTimeBy(SPINNER_DELAY_MILLIS / 2)
    assertEquals(1, indicators())
  }

  private companion object {
    const val TIMEOUT = 10_000L
  }

  @Test
  fun aTouchThatInterruptsAMoveLeavesLaterMovesWorking() {
    val session = show(FakeReader(readerSnapshot(reading(List(8) { readyPage(it) }))))
    drawn(0)
    composeRule.mainClock.autoAdvance = false
    composeRule.runOnUiThread { session.move(ReaderMove.To(3u)) }
    repeat(4) { composeRule.mainClock.advanceTimeByFrame() }
    tag(READER_TAG).performTouchInput {
      down(center)
      moveBy(Offset(width * 0.2f, 0f))
      moveBy(Offset(width * 0.2f, 0f))
      up()
    }
    composeRule.mainClock.autoAdvance = true
    composeRule.waitForIdle()
    composeRule.runOnUiThread { session.move(ReaderMove.To(6u)) }
    session.has("shown 6")
  }
}
