package moe.tarsin.ehviewer.rust.ui.login

import androidx.activity.ComponentActivity
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTextInput
import moe.tarsin.ehviewer.rust.ui.COMPACT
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
import uniffi.ehviewer.PasswordIcon

/** A tablet in landscape, as the original's screenshot gates render the expanded layout. */
internal const val EXPANDED = "w960dp-h600dp-xhdpi"

/**
 * The baselines of the sign-in screen in the states of the original's baselines (initial, errors,
 * password hidden and shown) and the states only this application has (the spinner and the failure
 * dialog), at the original's configurations. The form's flags are set the way Rust sets them.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class SignInScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val session = FakeSignInSession()

  private lateinit var focus: FocusManager

  private fun render() = composeRule.show {
    focus = LocalFocusManager.current
    SignInScreen(session)
  }

  private fun type(tag: String, text: String) =
    composeRule.onNodeWithTag(tag).performTextInput(text)

  /** Clears the focus, so a blinking cursor cannot make images differ, then compares [name]. */
  private fun capture(name: String) {
    composeRule.runOnIdle { focus.clearFocus(force = true) }
    composeRule.capture("signin", name)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInitial() {
    render()
    capture("compact_initial")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactUsernameError() {
    render()
    session.state.value = signInSnapshot(showUsernameError = true)
    capture("compact_username_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordError() {
    render()
    type(USERNAME_TAG, "user")
    session.state.value =
      signInSnapshot(showPasswordError = true, passwordIcon = PasswordIcon.ERROR_INFO)
    capture("compact_password_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactStickyErrors() {
    render()
    session.state.value =
      signInSnapshot(
        showUsernameError = true,
        showPasswordError = true,
        passwordIcon = PasswordIcon.ERROR_INFO,
      )
    capture("compact_sticky_errors")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordHidden() {
    render()
    type(USERNAME_TAG, "user")
    type(PASSWORD_TAG, "secret")
    capture("compact_password_hidden")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordVisible() {
    render()
    type(USERNAME_TAG, "user")
    type(PASSWORD_TAG, "secret")
    session.state.value =
      signInSnapshot(passwordHidden = false, passwordIcon = PasswordIcon.VISIBILITY_OFF)
    capture("compact_password_visible")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPasswordHiddenAgain() {
    render()
    type(PASSWORD_TAG, "secret")
    capture("compact_password_hidden_again")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBusy() {
    render()
    session.state.value = signInSnapshot(progressVisible = true, busy = true)
    capture("compact_busy")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFailureDialog() {
    render()
    session.state.value = signInSnapshot(dialog = FailureDialog, busy = true)
    capture("compact_failure_dialog")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedInitial() {
    render()
    capture("expanded_initial")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedStickyErrors() {
    render()
    session.state.value =
      signInSnapshot(
        showUsernameError = true,
        showPasswordError = true,
        passwordIcon = PasswordIcon.ERROR_INFO,
      )
    capture("expanded_sticky_errors")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedPasswordVisible() {
    render()
    type(PASSWORD_TAG, "secret")
    session.state.value =
      signInSnapshot(passwordHidden = false, passwordIcon = PasswordIcon.VISIBILITY_OFF)
    capture("expanded_password_visible")
  }
}
