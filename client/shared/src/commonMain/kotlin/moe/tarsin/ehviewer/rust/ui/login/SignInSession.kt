package moe.tarsin.ehviewer.rust.ui.login

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.SignInSnapshot
import uniffi.ehviewer.WebViewSignInSnapshot

/**
 * What the sign-in screen reads of its entry and the inputs it sends. The snapshot is Rust's; the
 * text of the fields is sent as typed and never read back.
 */
interface SignInSession {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<SignInSnapshot?>

  /** The snapshot now. */
  fun read(): SignInSnapshot?

  /** The username field's text changed. */
  fun setUsername(text: String)

  /** The password field's text changed. */
  fun setPassword(text: String)

  /** The sign-in button or the keyboard's action. */
  fun submit()

  /** The guest-mode button. */
  fun enterGuest()

  /** The password's visibility button. */
  fun togglePasswordVisibility()

  /** The registration button. */
  fun openRegistration()

  /** The button that signs in through the site's page. */
  fun openWebView()

  /** The failure dialog's button. */
  fun dismissFailure()
}

/** What the WebView sign-in screen reads of its entry and the one input it sends. */
interface WebViewSignInSession {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<WebViewSignInSnapshot?>

  /** The snapshot now. */
  fun read(): WebViewSignInSnapshot?

  /** The window area the page fills, in pixels. */
  fun place(area: PageArea)
}
