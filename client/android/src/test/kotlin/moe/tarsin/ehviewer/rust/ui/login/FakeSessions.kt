package moe.tarsin.ehviewer.rust.ui.login

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.PageLoading
import uniffi.ehviewer.PasswordIcon
import uniffi.ehviewer.SignInDialog
import uniffi.ehviewer.SignInScreenInterface
import uniffi.ehviewer.SignInSnapshot
import uniffi.ehviewer.SignInTexts
import uniffi.ehviewer.WebViewSignInScreenInterface
import uniffi.ehviewer.WebViewSignInSnapshot

/** The texts Rust gives the screen in the base locale. */
internal val EnglishTexts =
  SignInTexts(
    username = "Username",
    password = "Password",
    usernameError = "Username cannot be empty",
    passwordError = "Password cannot be empty",
    warning =
      "The content of this application is from the Internet. Some of it may do physical or " +
        "mental harm to you. You have learnt the risks above and would like to undertake " +
        "them. By continuing to use it, you agree to the above terms.",
    warningSecond = "By continuing to use it, you agree to the above terms.",
    registration = "Register",
    signIn = "Sign in",
    webView = "Sign in via WebView",
    guest = "Guest mode",
  )

/** A snapshot of the form as Rust shows it; the defaults are the untouched screen. */
internal fun signInSnapshot(
  texts: SignInTexts = EnglishTexts,
  showUsernameError: Boolean = false,
  showPasswordError: Boolean = false,
  passwordHidden: Boolean = true,
  passwordIcon: PasswordIcon = PasswordIcon.VISIBILITY,
  progressVisible: Boolean = false,
  busy: Boolean = false,
  dialog: SignInDialog? = null,
  focusClears: ULong = 0uL,
  notice: String? = null,
) =
  SignInSnapshot(
    texts = texts,
    showUsernameError = showUsernameError,
    showPasswordError = showPasswordError,
    passwordHidden = passwordHidden,
    passwordIcon = passwordIcon,
    progressVisible = progressVisible,
    busy = busy,
    dialog = dialog,
    focusClears = focusClears,
    notice = notice,
  )

/** The dialog Rust shows for a failed sign-in. */
internal val FailureDialog =
  SignInDialog(
    title = "Sign in failed",
    message = "Network error\nIf this issue continues, try \"Sign in via WebView\".",
    confirm = "Got it",
  )

/** A sign-in session whose snapshot a test sets and whose inputs it records in order. */
internal class FakeSignInSession(initial: SignInSnapshot? = signInSnapshot()) :
  SignInScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  val view = viewOf<SignInScreenInterface, SignInSnapshot>(this, state)

  override fun snapshot() = state.value

  override fun setUsername(text: String) {
    calls += "username:$text"
  }

  override fun setPassword(text: String) {
    calls += "password:$text"
  }

  override fun submit() {
    calls += "submit"
  }

  override fun enterGuest() {
    calls += "guest"
  }

  override fun togglePasswordVisibility() {
    calls += "visibility"
  }

  override fun openRegistration() {
    calls += "registration"
  }

  override fun openWebView() {
    calls += "web-view"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }

  override fun dismissFailure() {
    calls += "dismiss"
  }
}

/** The WebView screen's snapshot with the page available and nothing loaded. */
internal fun webViewSnapshot(
  available: Boolean = true,
  shown: Boolean = false,
  loading: PageLoading = PageLoading.Initializing,
) =
  WebViewSignInSnapshot(
    available = available,
    shown = shown,
    loading = loading,
    canGoBack = false,
    failureCode = null,
  )

/** A WebView sign-in session whose snapshot a test sets and whose areas it records. */
internal class FakeWebViewSession(initial: WebViewSignInSnapshot? = webViewSnapshot()) :
  WebViewSignInScreenInterface {
  val state = MutableStateFlow(initial)
  val areas = mutableListOf<PageArea>()
  val view = viewOf<WebViewSignInScreenInterface, WebViewSignInSnapshot>(this, state)

  override fun snapshot() = state.value

  override fun place(area: PageArea) {
    areas += area
  }
}
