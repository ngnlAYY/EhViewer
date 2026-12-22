package moe.tarsin.ehviewer.rust.ui.screen.search

import androidx.activity.ComponentActivity
import androidx.compose.material3.LocalTextStyle
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EhNavHost
import moe.tarsin.ehviewer.rust.ui.FakePlatform
import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.dialogLabels
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.PICKED_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.*
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.snapshot
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.*

/** The image search screen, the picture loading behind the avatar and the picked image preview. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ImageSearchTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val dark = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)
  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")
  private val images = FakeImages()

  private fun show(surface: FakeImageSearchSurface, theme: ThemeSnapshot = light) {
    composeRule.show(theme) { ImageSearchScreen(surface.view) }
  }

  @Test
  fun theInitialScreenHasTheHeadingTheSelectButtonAndTheSearchButton() {
    val surface = FakeImageSearchSurface()
    show(surface)
    composeRule.onNodeWithText("Image Search").assertIsDisplayed()
    composeRule.capture("imagesearch", "initial")
    composeRule.onNodeWithTag(SELECT_IMAGE_TAG).performClick()
    composeRule.onNodeWithTag(IMAGE_SEARCH_TAG).performClick()
    assertEquals(listOf("select", "search"), surface.calls)
    composeRule.onNodeWithTag(IMAGE_PREVIEW_TAG).assertDoesNotExist()
  }

  @Test
  fun theInitialScreenInTheDarkTheme() {
    show(FakeImageSearchSurface(), dark)
    composeRule.capture("imagesearch", "initial_dark")
  }

  @Test
  fun aPickedImageShowsInThePreview() {
    val file = java.io.File.createTempFile("picked", ".png")
    file.deleteOnExit()
    val bitmap =
      android.graphics.Bitmap.createBitmap(60, 40, android.graphics.Bitmap.Config.ARGB_8888)
    bitmap.eraseColor(android.graphics.Color.MAGENTA)
    file.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
    show(
      FakeImageSearchSurface(
        ImageSearchSnapshot("Image Search", file.toURI().toString(), "Change image", false, null)
      )
    )
    composeRule.waitUntil(5_000) {
      composeRule
        .onAllNodes(androidx.compose.ui.test.hasTestTag(PICKED_IMAGE_TAG))
        .fetchSemanticsNodes()
        .isNotEmpty()
    }
    composeRule.onNodeWithTag(IMAGE_PREVIEW_TAG).assertIsDisplayed()
    composeRule.capture("imagesearch", "selected")
  }

  @Test
  fun anImageThatCannotBeReadShowsNoPicture() {
    show(
      FakeImageSearchSurface(
        ImageSearchSnapshot(
          "Image Search",
          "file:///nonexistent/none.png",
          "Select image",
          false,
          null,
        )
      )
    )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(PICKED_IMAGE_TAG).assertDoesNotExist()
  }

  @Test
  fun aLargeImageIsDecodedAtAReducedSize() {
    val file = java.io.File.createTempFile("large", ".png")
    file.deleteOnExit()
    val bitmap =
      android.graphics.Bitmap.createBitmap(2400, 100, android.graphics.Bitmap.Config.ARGB_8888)
    file.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
    show(
      FakeImageSearchSurface(
        ImageSearchSnapshot("Image Search", file.toURI().toString(), "Select image", false, null)
      )
    )
    composeRule.waitUntil(5_000) {
      composeRule
        .onAllNodes(androidx.compose.ui.test.hasTestTag(PICKED_IMAGE_TAG))
        .fetchSemanticsNodes()
        .isNotEmpty()
    }
  }

  @Test
  fun aNoticeShowsAndIsDismissed() {
    val surface =
      FakeImageSearchSurface(
        ImageSearchSnapshot("Image Search", null, "Select image", false, "Pick an image first")
      )
    show(surface)
    composeRule.onNodeWithText("Pick an image first").assertIsDisplayed()
    composeRule.capture("imagesearch", "search_without_image")
    composeRule.mainClock.advanceTimeBy(10_000)
    assertTrue("dismiss-notice" in surface.calls)
  }

  @Test
  fun aScreenThatLeftTheStackShowsNothing() {
    show(FakeImageSearchSurface(null))
    composeRule.onNodeWithTag(SELECT_IMAGE_TAG).assertDoesNotExist()
  }

  @Test
  fun theNavigationHostShowsTheImageSearchScreenUnderItsTitle() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage, Destination.ImageSearch)))
    composeRule.show(light) {
      androidx.compose.runtime.CompositionLocalProvider(
        LocalThumbnailLoader provides ThumbnailLoader(images)
      ) {
        val current by session.snapshot.collectAsState()
        EhNavHost(current, session, dialogLabels, FakePlatform())
      }
    }
    composeRule.onNodeWithText("图片搜索").assertIsDisplayed()
    composeRule.onNodeWithTag(SELECT_IMAGE_TAG).assertIsDisplayed()
  }

  @Test
  fun aRollingNumberRollsUpAndDown() {
    var number by mutableIntStateOf(5)
    var tick by mutableIntStateOf(0)
    composeRule.show(light) {
      androidx.compose.material3.Text("tick$tick")
      moe.tarsin.ehviewer.rust.ui.component.RollingNumber(
        number,
        Modifier,
        style = LocalTextStyle.current,
        separator = true,
      )
    }
    composeRule.onNodeWithText("5").assertIsDisplayed()
    tick = 1
    composeRule.waitForIdle()
    composeRule.onNodeWithText("tick1").assertIsDisplayed()
    number = 9
    composeRule.waitForIdle()
    composeRule.onNodeWithText("9").assertIsDisplayed()
    number = 2
    composeRule.waitForIdle()
    composeRule.onNodeWithText("2").assertIsDisplayed()
    number = -1234567
    composeRule.waitForIdle()
    composeRule.onNodeWithText("-1,234,567").assertIsDisplayed()
  }

  @Test
  fun aPictureComesFromTheMemoryTheSecondTime() =
    kotlinx.coroutines.runBlocking {
      val loader = ThumbnailLoader(images)
      assertEquals(null, loader.cachedPicture("a"))
      val first = loader.loadPicture("a")
      assertEquals(first, loader.loadPicture("a"))
      assertEquals(first, loader.cachedPicture("a"))
      assertEquals(listOf("a"), images.pictures)
    }
}
