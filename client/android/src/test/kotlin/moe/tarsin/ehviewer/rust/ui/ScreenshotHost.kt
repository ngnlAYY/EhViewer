package moe.tarsin.ehviewer.rust.ui

import android.app.Application
import android.content.ComponentName
import android.graphics.Bitmap
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import java.nio.ByteBuffer
import java.time.Duration
import kotlinx.coroutines.launch
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.robolectric.Shadows.shadowOf
import uniffi.ehviewer.ThemeSnapshot

internal const val COMPACT = "w411dp-h891dp-xhdpi"

internal const val EXPANDED = "w960dp-h600dp-xhdpi"

internal const val SCREENSHOT_SDK = 36

internal val EXACT =
  RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = 0F))

internal const val SCREENSHOTS = "src/test/screenshots"

/** Longer than a component's transitions, so a capture never shows one half done. */
private const val SETTLE_MILLIS = 2_000L

private val DRAIN: Duration = Duration.ofMillis(100)

/**
 * The compose rule launches [ComponentActivity], which the application manifest lacks: the package
 * manager of the test application learns it first, and the main looper runs on after the rule
 * closed the activity, so work the activity dispatched is not dropped. Robolectric's bitmaps look
 * up their buffer classes on the first pixel copy of the process, which is safe only on the test's
 * own thread, so the rule makes that copy before a screen copies pixels on a worker thread.
 */
internal class RegisterHostActivity : TestWatcher() {
  override fun starting(description: Description) {
    val application = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(application.packageManager)
      .addActivityIfNotPresent(ComponentName(application, ComponentActivity::class.java))
    Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
      .copyPixelsFromBuffer(ByteBuffer.wrap(ByteArray(4)))
  }

  override fun finished(description: Description) {
    shadowOf(Looper.getMainLooper()).idleFor(DRAIN)
  }
}

/**
 * Hosts the tips of the screens as the application root does: a snackbar of a host over the content
 * and no padding for floating buttons.
 */
@Composable
internal fun WithTips(content: @Composable BoxScope.() -> Unit) {
  val host = remember { SnackbarHostState() }
  val scope = rememberCoroutineScope()
  CompositionLocalProvider(
    LocalTip provides { text -> scope.launch { host.showSnackbar(text) } },
    LocalRootPlatform provides remember { FakePlatform() },
    LocalSnackbarOffer provides { message, action -> host.offer(message, action) },
    LocalSnackbarFabPadding provides remember { mutableStateOf(0.dp) },
    LocalSideSheetSettled provides {},
  ) {
    Box(modifier = Modifier.fillMaxSize()) {
      content()
      SnackbarHost(host, Modifier.align(Alignment.BottomCenter))
    }
  }
}

@Composable
private fun Hosted(settings: ThemeSnapshot, content: @Composable BoxScope.() -> Unit) =
  EhTheme(settings) {
    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
      WithTips(content)
    }
  }

internal fun AndroidComposeTestRule<*, *>.show(
  settings: ThemeSnapshot = DefaultThemeSnapshot,
  content: @Composable BoxScope.() -> Unit,
) {
  setContent { Hosted(settings, content) }
  waitForIdle()
}

/**
 * Shows [content] as [show] does and gives back what recreates it from its saved state, as another
 * activity of the same process does.
 */
internal fun AndroidComposeTestRule<*, *>.showRestorable(
  content: @Composable BoxScope.() -> Unit
): () -> Unit {
  val tester = StateRestorationTester(this)
  tester.setContent { Hosted(DefaultThemeSnapshot, content) }
  waitForIdle()
  return {
    tester.emulateSavedInstanceStateRestore()
    waitForIdle()
  }
}

/** Compares the screen with the baseline `directory/name.png`. */
internal fun AndroidComposeTestRule<*, *>.capture(
  directory: String,
  name: String,
  settle: Boolean = true,
) {
  if (settle) mainClock.advanceTimeBy(SETTLE_MILLIS)
  waitForIdle()
  onRoot().captureRoboImage("$SCREENSHOTS/$directory/$name.png", EXACT)
}
