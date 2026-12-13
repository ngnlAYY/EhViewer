package com.hippo.ehviewer.ui.login

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.util.LocalWindowSizeClass
import com.ehviewer.core.ui.util.ProvideVectorPainterCache
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import com.hippo.ehviewer.bridge.screen.SignInScreenWire
import com.hippo.ehviewer.ui.LocalSharedTransitionScope
import com.hippo.ehviewer.ui.LocalSnackBarHostState
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.theme.CustomMotionScheme
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.LocalGlobalDialogState
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val COMPACT = "w411dp-h891dp-xhdpi"
private const val EXPANDED = "w960dp-h600dp-xhdpi"
private const val SCREENSHOTS = "src/test/screenshots/signin"

/**
 * Screenshot and interaction gate for [SignInScreen] (ADR 0009: render-only refactors keep pixels
 * and interactions). The baselines were recorded before the screen's state moved to Rust.
 *
 * The screen runs inside the providers `setMD3Content` and `MainActivity` give it. `EhTheme` reads
 * `Settings` through the native library, so the harness builds the same `MaterialTheme` with the
 * wallpaper colors Android 12+ uses. `Screen` needs a `MainActivity`; a constructed, never-created
 * one serves as `LocalContext`. Rust's answers come from `sign_in_screen_wire.tsv`, so every action
 * the screen sends must be one the Rust tests answered. Focus is cleared before each capture so a
 * blinking cursor cannot make images differ.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class SignInScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val rules: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private lateinit var focusManager: FocusManager

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInitial() {
    showScreen()
    capture("compact_initial")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactUsernameError() {
    showScreen()
    button(R.string.sign_in).performClick()
    capture("compact_username_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordError() {
    showScreen()
    field(USERNAME).performTextInput("user")
    button(R.string.sign_in).performClick()
    capture("compact_password_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactStickyErrors() {
    showScreen()
    button(R.string.sign_in).performClick()
    field(USERNAME).performTextInput("user")
    button(R.string.sign_in).performClick()
    field(USERNAME).performTextClearance()
    button(R.string.sign_in).performClick()
    capture("compact_sticky_errors")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordHidden() {
    showScreen()
    field(USERNAME).performTextInput("user")
    field(PASSWORD).performTextInput("secret")
    capture("compact_password_hidden")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordVisible() {
    showScreen()
    field(USERNAME).performTextInput("user")
    field(PASSWORD).performTextInput("secret")
    visibilityToggle().performClick()
    capture("compact_password_visible")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordHiddenAgain() {
    showScreen()
    field(PASSWORD).performTextInput("secret")
    visibilityToggle().performClick()
    visibilityToggle().performClick()
    capture("compact_password_hidden_again")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedInitial() {
    showScreen()
    capture("expanded_initial")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedStickyErrors() {
    showScreen()
    button(R.string.sign_in).performClick()
    field(USERNAME).performTextInput("user")
    button(R.string.sign_in).performClick()
    field(USERNAME).performTextClearance()
    button(R.string.sign_in).performClick()
    capture("expanded_sticky_errors")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedPasswordVisible() {
    showScreen()
    field(PASSWORD).performTextInput("secret")
    visibilityToggle().performClick()
    capture("expanded_password_visible")
  }

  private fun showScreen() {
    val host = Robolectric.buildActivity(MainActivity::class.java).get()
    composeRule.setContent {
      CompositionLocalProvider(LocalContext provides host) {
        MaterialTheme(
          colorScheme = dynamicLightColorScheme(host),
          motionScheme = CustomMotionScheme,
        ) {
          CompositionLocalProvider(
            LocalContentColor provides MaterialTheme.colorScheme.onBackground
          ) {
            ProvideVectorPainterCache {
              val dialogState = remember { DialogState() }
              CompositionLocalProvider(LocalGlobalDialogState provides dialogState) {
                Box(modifier = Modifier.fillMaxSize()) {
                  CompositionLocalProvider(
                    LocalSnackBarHostState provides remember { SnackbarHostState() },
                    LocalWindowSizeClass provides currentWindowAdaptiveInfoV2().windowSizeClass,
                  ) {
                    focusManager = LocalFocusManager.current
                    Scaffold {
                      SharedTransitionLayout {
                        CompositionLocalProvider(LocalSharedTransitionScope provides this) {
                          CompositionLocalProvider(
                            LocalSignInScreenCall provides SignInScreenWire::nativeCall
                          ) {
                            AnimatedVisibility(visible = true) {
                              SignInScreen(EmptyDestinationsNavigator)
                            }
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
    composeRule.waitForIdle()
  }

  private fun string(id: Int) = composeRule.activity.getString(id)

  private fun button(id: Int) =
    composeRule.onNode(
      SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
        .and(hasExactText(string(id)))
    )

  private fun hasExactText(text: String) =
    SemanticsMatcher("text is \"$text\"") { node ->
      node.config.getOrNull(SemanticsProperties.Text)?.map { it.text } == listOf(text)
    }

  private fun field(index: Int): SemanticsNodeInteraction =
    composeRule.onAllNodes(hasSetTextAction())[index]

  private fun visibilityToggle() =
    composeRule.onNode(
      SemanticsMatcher("icon button without text") { node ->
        node.config.getOrNull(SemanticsProperties.Role) == Role.Button &&
          node.config.getOrNull(SemanticsProperties.Text) == null
      }
    )

  private fun capture(name: String) {
    composeRule.runOnIdle { focusManager.clearFocus(force = true) }
    composeRule.mainClock.advanceTimeBy(REVEAL_SETTLE_MILLIS)
    composeRule.waitForIdle()
    composeRule.onRoot().captureRoboImage("$SCREENSHOTS/$name.png", EXACT)
  }

  /** `createAndroidComposeRule` launches [ComponentActivity], which the app manifest lacks. */
  private class RegisterHostActivity : TestWatcher() {
    override fun starting(description: Description) {
      val app = ApplicationProvider.getApplicationContext<Application>()
      shadowOf(app.packageManager)
        .addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
    }
  }

  private companion object {
    const val USERNAME = 0
    const val PASSWORD = 1

    /** Any changed pixel fails verification. */
    val EXACT =
      RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = 0F))

    /** Longer than the secure field's last-typed reveal, so captures never show it. */
    const val REVEAL_SETTLE_MILLIS = 2_000L
  }
}
