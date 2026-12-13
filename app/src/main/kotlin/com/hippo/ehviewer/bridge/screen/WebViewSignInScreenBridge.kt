@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.cbor.ByteString
import kotlinx.serialization.encodeToByteArray

/** What happened on the `WebView` sign-in screen, or to an effect Android ran. */
@Serializable
internal enum class WebViewSignInScreenAction {
  /** A new screen; the only action without a state. */
  @SerialName("start") START,

  /** The screen's `LaunchedEffect` started. */
  @SerialName("launched") LAUNCHED,

  /** The session attempt began. */
  @SerialName("attemptBegun") ATTEMPT_BEGUN,

  /** The page's loading state changed. */
  @SerialName("pageChanged") PAGE_CHANGED,

  /** The completion ended. */
  @SerialName("signInFinished") SIGN_IN_FINISHED,
}

/** How a completion ended. */
@Serializable
internal enum class SignInOutcome {
  @SerialName("committed") COMMITTED,

  /** A newer sign-in or sign-out superseded the attempt. */
  @SerialName("superseded") SUPERSEDED,

  /** Flushing the cookies or the follow-up requests failed. */
  @SerialName("failed") FAILED,

  /** The screen left while it ran. */
  @SerialName("cancelled") CANCELLED,
}

/**
 * V1 request. [state] is the opaque state the previous answer gave. A page change carries
 * [finished], and the cookie store's [cloudflareBypassed] and [signedIn]; a finished sign-in its
 * [outcome].
 */
@Serializable
internal class WebViewSignInScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: WebViewSignInScreenAction,
  val finished: Boolean = false,
  val cloudflareBypassed: Boolean = false,
  val signedIn: Boolean = false,
  val outcome: SignInOutcome? = null,
)

/** What the screen renders: whether the attempt began, so the `WebView` shows. */
@Serializable internal data class WebViewSignInScreenView(val showWebView: Boolean)

/** An effect Android runs. */
@Serializable
internal enum class WebViewSignInScreenEffect {
  /** Begin a session attempt and keep its token. */
  @SerialName("beginSignIn") BEGIN_SIGN_IN,

  /** Report each change of the page's loading state while the screen stays. */
  @SerialName("watchPages") WATCH_PAGES,
  @SerialName("disableDesktopSite") DISABLE_DESKTOP_SITE,

  /** Flush the cookie store, then complete the attempt. */
  @SerialName("completeSignIn") COMPLETE_SIGN_IN,
  @SerialName("destroyWebView") DESTROY_WEB_VIEW,
  @SerialName("popBack") POP_BACK,
}

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class WebViewSignInScreenPlan(
  @ByteString val state: ByteArray,
  val view: WebViewSignInScreenView,
  val effects: List<WebViewSignInScreenEffect>,
)

/** The V1 native call. */
internal typealias WebViewSignInScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::web_view_sign_in` operation. */
internal val nativeWebViewSignInScreen: WebViewSignInScreenCall = ::nativeWebViewSignInScreenV1

/** Applies one action and validates the answer's envelope. */
internal fun planWebViewSignInScreen(
  request: WebViewSignInScreenRequest,
  nativeCall: WebViewSignInScreenCall = nativeWebViewSignInScreen,
): WebViewSignInScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<WebViewSignInScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "WebViewSignInScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "webViewSignInScreen") {
    "Unexpected WebView sign-in screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  return checkNotNull(envelope.payload) { "Missing WebView sign-in screen payload" }
}

/** V1 `eh_domain::screen::web_view_sign_in` operation. */
private external fun nativeWebViewSignInScreenV1(request: ByteBuffer, size: Int): ByteArray
