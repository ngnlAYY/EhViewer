package moe.tarsin.ehviewer.rust.ui.login

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.WithTips
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.PasswordIcon

/** Longer than the tip of a notice stays. */
private const val NOTICE_MILLIS = 6_000L

/** The sign-in screen over a session whose snapshot the test sets and whose inputs it records. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class SignInScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun show(session: FakeSignInSession) {
    composeRule.setContent { EhTheme { WithTips { SignInScreen(session.view) } } }
    composeRule.waitForIdle()
  }

  @Test
  fun theFormShowsRustsTextsAndEveryButton() {
    show(FakeSignInSession())
    for (text in
      listOf("Username", "Password", "Register", "Sign in", "Sign in via WebView", "Guest mode")) {
      composeRule.onNodeWithText(text).assertIsDisplayed()
    }
    composeRule.onNodeWithText(EnglishTexts.warningSecond).assertIsDisplayed()
  }

  @Test
  fun theTypedTextReachesRustBeforeTheSubmit() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithTag(USERNAME_TAG).performTextInput("user")
    composeRule.onNodeWithTag(PASSWORD_TAG).performTextInput("secret")
    composeRule.onNodeWithText("Sign in").performClick()
    assertEquals(listOf("username:user", "password:secret", "submit"), session.calls)
  }

  @Test
  fun theKeyboardActionOfThePasswordSubmits() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithTag(PASSWORD_TAG).performTextInput("secret")
    composeRule.onNodeWithTag(PASSWORD_TAG).performImeAction()
    assertEquals(listOf("username:", "password:secret", "submit"), session.calls)
  }

  @Test
  fun theOtherButtonsCallTheirInputs() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithText("Register").performClick()
    composeRule.onNodeWithText("Sign in via WebView").performClick()
    composeRule.onNodeWithText("Guest mode").performClick()
    composeRule.onNodeWithTag(VISIBILITY_TAG).performClick()
    assertEquals(listOf("registration", "web-view", "guest", "visibility"), session.calls)
  }

  @Test
  fun anErrorShowsItsTextAndThePasswordsErrorIconReplacesTheToggle() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithText(EnglishTexts.usernameError).assertDoesNotExist()
    session.state.value =
      signInSnapshot(
        showUsernameError = true,
        showPasswordError = true,
        passwordIcon = PasswordIcon.ERROR_INFO,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText(EnglishTexts.usernameError).assertIsDisplayed()
    composeRule.onNodeWithText(EnglishTexts.passwordError).assertIsDisplayed()
    composeRule.onNodeWithTag(VISIBILITY_TAG).assertDoesNotExist()
  }

  @Test
  fun theToggleShowsTheStateOfThePasswordsVisibility() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithTag(VISIBILITY_TAG).assertIsDisplayed()
    session.state.value =
      signInSnapshot(passwordHidden = false, passwordIcon = PasswordIcon.VISIBILITY_OFF)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(VISIBILITY_TAG).assertIsDisplayed()
  }

  @Test
  fun theSpinnerShowsWhileASignInRuns() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithTag(SPINNER_TAG).assertDoesNotExist()
    session.state.value = signInSnapshot(progressVisible = true, busy = true)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(SPINNER_TAG).assertIsDisplayed()
  }

  @Test
  fun theFailureDialogShowsTheTextAndItsButtonDismissesIt() {
    val session = FakeSignInSession(signInSnapshot(dialog = FailureDialog, busy = true))
    show(session)
    composeRule.onNodeWithText("Sign in failed").assertIsDisplayed()
    composeRule.onNodeWithText(FailureDialog.message).assertIsDisplayed()
    composeRule.onNodeWithTag(FAILURE_CONFIRM_TAG).performClick()
    assertEquals(listOf("dismiss"), session.calls)
  }

  @Test
  fun aClearFocusRequestMovesTheFocusOutOfTheFields() {
    val session = FakeSignInSession()
    show(session)
    composeRule.onNodeWithTag(USERNAME_TAG).performClick()
    composeRule.onNodeWithTag(USERNAME_TAG).assertIsFocused()
    session.state.value = signInSnapshot(focusClears = 1uL)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(USERNAME_TAG).assertIsNotFocused()
  }

  @Test
  fun anEntryThatLeftTheStackKeepsItsLastForm() {
    val session = FakeSignInSession()
    show(session)
    session.state.value = null
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(USERNAME_TAG).assertIsDisplayed()
  }

  @Test
  fun aNoticeShowsOnceAndIsDismissed() {
    val session = FakeSignInSession(signInSnapshot(notice = "Signed out"))
    show(session)
    composeRule.onNodeWithText("Signed out").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(NOTICE_MILLIS)
    composeRule.waitForIdle()
    assertEquals(listOf("dismiss-notice"), session.calls)
  }
}
