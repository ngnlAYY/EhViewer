package com.hippo.ehviewer.ui.reader

import android.app.Activity
import android.app.Application
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import androidx.activity.ComponentActivity
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.core.content.FileProvider
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.BuildConfig.APPLICATION_ID
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.gallery.PageStatus
import com.hippo.ehviewer.gallery.status
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/page_actions"

/**
 * Screenshot gate for the page actions (`PageActions.kt`): the sheet a long press on a reader page
 * opens, and what sharing, copying and saving a page do (ADR 0009: render-only refactors keep
 * pixels and interactions). Recorded before the actions' steps move to Rust.
 *
 * The reader shows [MemoryPageLoader]'s pages, and saving a page only records where it would go.
 * The chooser, the clipboard, the media store and the document picker are Robolectric's, so nothing
 * leaves the host. `Settings` is the host build's: each test writes the navigation overlay's and
 * the long press's settings, and they are put back afterwards.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class PageActionsScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
  private val saves = CopyOnWriteArrayList<String>()
  private var saving = true
  private val loader by lazy {
    MemoryPageLoader(scope) { index, file ->
      saves += "$index $file"
      saving
    }
  }
  private lateinit var activity: MainActivity

  private var saved = Triple(true, false, true)

  @Before
  fun saveSettings() {
    clearFileProviderRoots()
    saved =
      Triple(
        Settings.showNavigationOverlayNewUser.value,
        Settings.showNavigationOverlayOnStart.value,
        Settings.readerLongTapAction.value,
      )
  }

  @After
  fun restore() {
    scope.cancel()
    runBlocking { write(saved) }
  }

  private suspend fun write(settings: Triple<Boolean, Boolean, Boolean>) =
    Settings.withMutableSnapshot {
      it[Settings.showNavigationOverlayNewUser] = settings.first
      it[Settings.showNavigationOverlayOnStart] = settings.second
      it[Settings.readerLongTapAction] = settings.third
    }

  private fun text(id: Int, vararg args: Any) = composeRule.activity.getString(id, *args)

  private fun shown(text: String) =
    composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()

  private fun awaitText(text: String) = awaitIdle { shown(text) }

  /** Opens the first page's sheet with a long press. */
  private fun showSheet() {
    runBlocking { write(Triple(false, false, true)) }
    host.show {
      val context = LocalContext.current
      SideEffect { activity = context as MainActivity }
      Screen(EmptyDestinationsNavigator) { ReaderScreen(loader, null) }
    }
    composeRule.waitUntil(TIMEOUT) { loader.pages[0].status is PageStatus.Ready }
    composeRule.onRoot().performTouchInput { longClick(center) }
    awaitText(text(R.string.action_share))
  }

  private fun tap(id: Int) = composeRule.onNodeWithText(text(id)).performClick()

  /**
   * Waits for [condition], idling the main looper in between: the actions hop to the main thread
   * from the IO dispatcher, which `waitUntil` alone does not run.
   */
  private fun awaitIdle(condition: () -> Boolean) {
    val end = System.currentTimeMillis() + TIMEOUT
    while (!condition()) {
      check(System.currentTimeMillis() < end) { "Condition still not satisfied after $TIMEOUT ms" }
      composeRule.waitForIdle()
      Thread.sleep(POLL)
    }
  }

  /**
   * `FileProvider` keeps each authority's roots for the process, and every test's external cache is
   * in another Robolectric directory, so the roots are dropped before each test.
   */
  private fun clearFileProviderRoots() {
    val cache = FileProvider::class.java.getDeclaredField("sCache").apply { isAccessible = true }
    (cache.get(null) as MutableMap<*, *>).clear()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPageSheet() {
    showSheet()
    host.capture("compact_page_sheet")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactShareOpensTheChooser() {
    showSheet()
    tap(R.string.action_share)
    awaitIdle { shadowOf(activity).peekNextStartedActivity() != null }
    val chooser = shadowOf(activity).nextStartedActivity
    assertEquals(Intent.ACTION_CHOOSER, chooser.action)
    assertEquals(text(R.string.share_image), chooser.getStringExtra(Intent.EXTRA_TITLE))
    val send = checkNotNull(chooser.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java))
    assertEquals(Intent.ACTION_SEND, send.action)
    assertEquals("image/png", send.type)
    val stream = checkNotNull(send.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java))
    assertEquals("$APPLICATION_ID.fileprovider", stream.authority)
    assertTrue(stream.path!!.endsWith("/Reader - 1.png"), stream.toString())
    assertNull(send.getStringExtra(Intent.EXTRA_TEXT))
    assertEquals(1, saves.size)
    assertTrue(saves.single().startsWith("0 /"), saves.single())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactShareCannotSave() {
    saving = false
    showSheet()
    tap(R.string.action_share)
    awaitText(text(R.string.error_cant_save_image))
    assertNull(shadowOf(activity).peekNextStartedActivity())
    host.capture("compact_cannot_save")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCopyPutsTheImageOnTheClipboard() {
    showSheet()
    tap(R.string.action_copy)
    val clipboard =
      ApplicationProvider.getApplicationContext<Application>()
        .getSystemService(ClipboardManager::class.java)
    awaitIdle { clipboard.primaryClip != null }
    val uri = clipboard.primaryClip!!.getItemAt(0).uri
    assertEquals("$APPLICATION_ID.fileprovider", uri.authority)
    composeRule.mainClock.advanceTimeBy(SETTLE)
    assertFalse(shown(text(R.string.copied_to_clipboard)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSaveToPictures() {
    showSheet()
    tap(R.string.action_save)
    awaitText(text(R.string.image_saved, "Pictures/EhViewer/Reader - 1.png"))
    assertEquals(1, saves.size)
    host.capture("compact_saved")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailedSaveSaysBoth() {
    saving = false
    showSheet()
    tap(R.string.action_save)
    awaitText(text(R.string.error_cant_save_image))
    assertFalse(shown(text(R.string.image_saved, "Pictures/EhViewer/Reader - 1.png")))
    composeRule.mainClock.advanceTimeBy(SNACKBAR)
    awaitText(text(R.string.image_saved, "Pictures/EhViewer/Reader - 1.png"))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSaveToAPickedDocument() {
    showSheet()
    tap(R.string.action_save_to)
    awaitIdle { shadowOf(activity).peekNextStartedActivityForResult() != null }
    val request = shadowOf(activity).nextStartedActivityForResult
    assertEquals(Intent.ACTION_CREATE_DOCUMENT, request.intent.action)
    assertEquals("image/png", request.intent.type)
    assertEquals("Reader - 1.png", request.intent.getStringExtra(Intent.EXTRA_TITLE))
    composeRule.runOnUiThread {
      shadowOf(activity)
        .receiveResult(request.intent, Activity.RESULT_OK, Intent().setData(Uri.parse(DOCUMENT)))
    }
    awaitText(text(R.string.image_saved, DOCUMENT_PATH))
    assertEquals(listOf("0 $DOCUMENT_PATH"), saves)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDismissedPickerSavesNothing() {
    showSheet()
    tap(R.string.action_save_to)
    awaitIdle { shadowOf(activity).peekNextStartedActivityForResult() != null }
    val request = shadowOf(activity).nextStartedActivityForResult
    composeRule.runOnUiThread {
      shadowOf(activity).receiveResult(request.intent, Activity.RESULT_CANCELED, null)
    }
    composeRule.mainClock.advanceTimeBy(SETTLE)
    composeRule.waitForIdle()
    assertEquals(emptyList(), saves)
    assertFalse(shown(text(R.string.image_saved, DOCUMENT_PATH)))
  }

  private companion object {
    const val TIMEOUT = 10_000L
    const val SETTLE = 2_000L
    const val POLL = 10L

    /** Longer than a short snackbar shows. */
    const val SNACKBAR = 5_000L
    const val DOCUMENT_PATH = "/storage/emulated/0/Download/Reader - 1.png"
    const val DOCUMENT = "file://$DOCUMENT_PATH"
  }
}
