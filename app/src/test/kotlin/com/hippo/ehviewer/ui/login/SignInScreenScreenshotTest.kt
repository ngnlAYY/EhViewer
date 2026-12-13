package com.hippo.ehviewer.ui.login

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.bridge.screen.SignInScreenWire
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/signin"

/**
 * Screenshot and interaction gate for [SignInScreen] (ADR 0009: render-only refactors keep pixels
 * and interactions). The baselines were recorded before the screen's state moved to Rust.
 *
 * [ScreenshotHost] renders it. Rust's answers come from `sign_in_screen_wire.tsv`, so every action
 * the screen sends must be one the Rust tests answered.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class SignInScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val rules: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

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

  private fun showScreen() =
    host.show(LocalSignInScreenCall provides SignInScreenWire::nativeCall) {
      SignInScreen(EmptyDestinationsNavigator)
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

  private fun capture(name: String) = host.capture(name)

  private companion object {
    const val USERNAME = 0
    const val PASSWORD = 1
  }
}
