package com.hippo.ehviewer.ui

import android.app.Application
import android.content.ComponentName
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ProvidedValue
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.ui.util.LocalSnackBarFabPadding
import com.ehviewer.core.ui.util.LocalWindowSizeClass
import com.ehviewer.core.ui.util.ProvideVectorPainterCache
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import com.hippo.ehviewer.ui.theme.CustomMotionScheme
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.LocalGlobalDialogState
import java.time.Duration
import me.zhanghai.compose.preference.ProvidePreferenceTheme
import me.zhanghai.compose.preference.preferenceTheme
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf

/** A phone in portrait, as the screenshot gates render it. */
internal const val COMPACT = "w411dp-h891dp-xhdpi"

/** A tablet in landscape, as the screenshot gates render it. */
internal const val EXPANDED = "w960dp-h600dp-xhdpi"

/** Any changed pixel fails verification. */
internal val EXACT =
  RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = 0F))

/**
 * Longer than the secure field's last-typed reveal and the screens' enter animations, so captures
 * never show either.
 */
private const val SETTLE_MILLIS = 2_000L

/** How long [RegisterHostActivity] runs the main looper on after the compose rule closed. */
private val DRAIN: Duration = Duration.ofMillis(100)

/**
 * `createAndroidComposeRule` launches [ComponentActivity], which the app manifest lacks.
 *
 * Once the compose rule has closed the activity, this runs what is left on the main looper.
 * Robolectric clears that looper between tests; when it dropped the message `AndroidUiDispatcher`
 * posts for work the closing screen dispatched, the dispatcher waited for it forever, so no global
 * snapshot write reached recomposition again in the sandbox and a later test class's paging list
 * never left loading.
 */
internal class RegisterHostActivity : TestWatcher() {
  override fun starting(description: Description) {
    val app = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(app.packageManager)
      .addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
  }

  override fun finished(description: Description) {
    shadowOf(Looper.getMainLooper()).idleFor(DRAIN)
  }
}

/**
 * Renders a destination screen inside the providers `setMD3Content` and `MainActivity` give it (ADR
 * 0009: render-only refactors keep pixels and interactions).
 *
 * `EhTheme` reads `Settings` through the native library, so the host builds the same
 * `MaterialTheme` with the wallpaper colors Android 12+ uses. The snackbar host and the padding it
 * gives floating buttons are `MainActivity`'s. `Screen` needs a `MainActivity`; a constructed,
 * never-created one serves as `LocalContext`. [locals] replace the library calls the screen's state
 * goes through with wire tables. With [restoration], the screen renders through it, so a test can
 * recreate it from its saved state.
 */
internal class ScreenshotHost(
  private val rule: AndroidComposeTestRule<*, *>,
  private val directory: String,
) {
  private lateinit var focusManager: FocusManager

  fun show(
    vararg locals: ProvidedValue<*>,
    restoration: StateRestorationTester? = null,
    screen: @Composable AnimatedVisibilityScope.() -> Unit,
  ) {
    val host = Robolectric.buildActivity(MainActivity::class.java).get()
    val setContent: (@Composable () -> Unit) -> Unit =
      restoration?.let { it::setContent } ?: rule::setContent
    setContent {
      CompositionLocalProvider(LocalContext provides host) {
        MaterialTheme(
          colorScheme = dynamicLightColorScheme(host),
          motionScheme = CustomMotionScheme,
        ) {
          CompositionLocalProvider(
            LocalContentColor provides MaterialTheme.colorScheme.onBackground
          ) {
            val preferenceTheme =
              preferenceTheme(
                iconColor = MaterialTheme.colorScheme.primary,
                titleTextStyle = MaterialTheme.typography.titleMedium,
              )
            ProvidePreferenceTheme(preferenceTheme) {
              ProvideVectorPainterCache {
                val dialogState = remember { DialogState() }
                CompositionLocalProvider(LocalGlobalDialogState provides dialogState) {
                  Box(modifier = Modifier.fillMaxSize()) {
                    val density = LocalDensity.current
                    var snackbarFabPadding by remember { mutableStateOf(0.dp) }
                    val snackbarState = remember { SnackbarHostState() }
                    CompositionLocalProvider(
                      LocalSnackBarHostState provides snackbarState,
                      LocalSnackBarFabPadding provides
                        animateDpAsState(snackbarFabPadding, label = "SnackbarFabPadding"),
                      LocalWindowSizeClass provides currentWindowAdaptiveInfoV2().windowSizeClass,
                    ) {
                      focusManager = LocalFocusManager.current
                      Scaffold(
                        snackbarHost = {
                          SnackbarHost(
                            hostState = snackbarState,
                            modifier =
                              Modifier.onGloballyPositioned {
                                with(density) { snackbarFabPadding = it.size.height.toDp() }
                              },
                          )
                        }
                      ) {
                        SharedTransitionLayout {
                          CompositionLocalProvider(LocalSharedTransitionScope provides this) {
                            CompositionLocalProvider(*locals) {
                              AnimatedVisibility(visible = true) { screen() }
                            }
                          }
                        }
                      }
                    }
                    dialogState.Place()
                  }
                }
              }
            }
          }
        }
      }
    }
    rule.waitForIdle()
  }

  /** Clears the focus, so a blinking cursor cannot make images differ, then compares [name]. */
  fun capture(name: String) {
    rule.runOnIdle { focusManager.clearFocus(force = true) }
    rule.mainClock.advanceTimeBy(SETTLE_MILLIS)
    rule.waitForIdle()
    rule.onRoot().captureRoboImage("$directory/$name.png", EXACT)
  }
}
