package moe.tarsin.ehviewer.rust.ui

import android.app.Application
import android.content.ComponentName
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import java.time.Duration
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.robolectric.Shadows.shadowOf
import uniffi.ehviewer.ThemeSnapshot

/** A phone in portrait, as the screenshot gates render it. */
internal const val COMPACT = "w411dp-h891dp-xhdpi"

/** A tablet in landscape, as the screenshot gates render it. */
internal const val EXPANDED = "w960dp-h600dp-xhdpi"

/** The Android level the screenshots render on. */
internal const val SCREENSHOT_SDK = 36

/** Any changed pixel fails verification. */
internal val EXACT =
  RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = 0F))

/** The root of every screenshot of this directory. */
internal const val SCREENSHOTS = "src/test/screenshots"

/** Longer than the animations of the components, so a capture never shows one. */
private const val SETTLE_MILLIS = 2_000L

private val DRAIN: Duration = Duration.ofMillis(100)

/**
 * The compose rule launches [ComponentActivity], which the application manifest lacks: the package
 * manager of the test application learns it first, and the main looper runs on after the rule
 * closed the activity, so work the activity dispatched is not dropped.
 */
internal class RegisterHostActivity : TestWatcher() {
  override fun starting(description: Description) {
    val application = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(application.packageManager)
      .addActivityIfNotPresent(ComponentName(application, ComponentActivity::class.java))
  }

  override fun finished(description: Description) {
    shadowOf(Looper.getMainLooper()).idleFor(DRAIN)
  }
}

/** Renders [content] in the application theme on a background-colored surface. */
internal fun AndroidComposeTestRule<*, *>.show(
  settings: ThemeSnapshot = DefaultThemeSnapshot,
  content: @Composable BoxScope.() -> Unit,
) {
  setContent {
    EhTheme(settings) {
      Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box(modifier = Modifier.fillMaxSize(), content = content)
      }
    }
  }
  waitForIdle()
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
