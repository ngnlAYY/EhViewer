package com.hippo.ehviewer.ui.reader

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.gallery.PageLoader
import com.hippo.ehviewer.gallery.PageStatus
import com.hippo.ehviewer.gallery.status
import com.hippo.ehviewer.image.byteBufferSource
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import okio.Path
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/reader"

/**
 * Screenshot gate for [ReaderScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), recorded before its steps move to Rust.
 *
 * The reader renders three generated pages through a [PageLoader] that decodes them from memory, so
 * no test reads the site, the database or an archive: the host library has no archive reader, so a
 * missing archive is the only opening of an archive these tests render, and the archive password
 * dialog gets its baselines after the move, with fakes. `Settings` is the host build's: each test
 * writes whether the navigation overlay shows for a new user and on every start, and they are put
 * back afterwards.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class ReaderScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var saved = true to false

  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

  @Before
  fun saveSettings() {
    saved =
      Settings.showNavigationOverlayNewUser.value to Settings.showNavigationOverlayOnStart.value
  }

  @After
  fun restore() {
    scope.cancel()
    runBlocking { write(saved.first, saved.second) }
  }

  private suspend fun write(newUser: Boolean, onStart: Boolean) = Settings.withMutableSnapshot {
    it[Settings.showNavigationOverlayNewUser] = newUser
    it[Settings.showNavigationOverlayOnStart] = onStart
  }

  private fun png(color: Int): ByteArray {
    val bitmap = Bitmap.createBitmap(PAGE_WIDTH, PAGE_HEIGHT, Bitmap.Config.ARGB_8888)
    Canvas(bitmap).drawColor(color)
    return ByteArrayOutputStream()
      .also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
      .toByteArray()
  }

  private val loader by lazy {
    object : PageLoader(scope, null, 0, PAGES.size) {
      override val title = "Reader"

      override fun getImageExtension(index: Int) = "png"

      override fun save(index: Int, file: Path) = false

      override fun openSource(index: Int) =
        png(PAGES[index]).let { bytes ->
          byteBufferSource(
            ByteBuffer.allocateDirect(bytes.size).apply {
              put(bytes)
              flip()
            }
          ) {}
        }

      override fun prefetchPages(pages: List<Int>, bounds: IntRange) = Unit

      override fun onRequest(index: Int, force: Boolean, orgImg: Boolean) {
        notifySourceReady(index)
      }
    }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  private fun overlayShown() =
    composeRule.onAllNodesWithText(text(R.string.nav_zone_left)).fetchSemanticsNodes().isNotEmpty()

  private fun showPages(newUser: Boolean, onStart: Boolean) {
    runBlocking { write(newUser, onStart) }
    host.show { Screen(EmptyDestinationsNavigator) { ReaderScreen(loader, null) } }
    composeRule.waitUntil(TIMEOUT) { loader.pages[0].status is PageStatus.Ready }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewUserOverlay() {
    showPages(newUser = true, onStart = false)
    assertTrue(overlayShown())
    assertFalse(Settings.showNavigationOverlayNewUser.value)
    host.capture("compact_new_user_overlay")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactOverlayOnStart() {
    showPages(newUser = false, onStart = true)
    assertTrue(overlayShown())
    assertEquals(
      false to true,
      Settings.showNavigationOverlayNewUser.value to Settings.showNavigationOverlayOnStart.value,
    )
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPages() {
    showPages(newUser = false, onStart = false)
    assertFalse(overlayShown())
    host.capture("compact_pages")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTapHidesTheOverlayAndShowsTheBars() {
    showPages(newUser = true, onStart = false)
    composeRule.onRoot().performTouchInput { click(center) }
    composeRule.waitUntil(TIMEOUT) { !overlayShown() }
    host.capture("compact_tap_shows_bars")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactMissingArchive() {
    host.show {
      ReaderScreen(ReaderScreenArgs.Archive(MISSING), EmptyDestinationsNavigator)
    }
    composeRule.waitUntil(TIMEOUT) {
      composeRule.onAllNodes(hasText(MISSING, substring = true)).fetchSemanticsNodes().isNotEmpty()
    }
    host.capture("compact_missing_archive")
  }

  private companion object {
    const val TIMEOUT = 5_000L
    const val PAGE_WIDTH = 300
    const val PAGE_HEIGHT = 400
    const val MISSING = "/nonexistent/reader.cbz"
    val PAGES =
      listOf(Color.rgb(0xC6, 0x28, 0x28), Color.rgb(0x2E, 0x7D, 0x32), Color.rgb(0x15, 0x65, 0xC0))
  }
}
