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

/** What happened on the sign-in screen, or to an effect Android ran. */
@Serializable
internal enum class SignInScreenAction {
  /** A new screen; the only action without a state. */
  @SerialName("start") START,

  /** Android recreated the screen from its saved state. */
  @SerialName("restore") RESTORE,

  /** The sign-in button or the password field's keyboard action. */
  @SerialName("submit") SUBMIT,
  @SerialName("enterGuest") ENTER_GUEST,
  @SerialName("togglePasswordVisibility") TOGGLE_PASSWORD_VISIBILITY,
  @SerialName("openRegistration") OPEN_REGISTRATION,
  @SerialName("openWebView") OPEN_WEB_VIEW,
  @SerialName("signInCompleted") SIGN_IN_COMPLETED,
  @SerialName("failureDialogCompleted") FAILURE_DIALOG_COMPLETED,
  @SerialName("guestCompleted") GUEST_COMPLETED,
}

/** How a password sign-in ended. */
@Serializable
internal enum class SignInScreenOutcome {
  @SerialName("accepted") ACCEPTED,
  @SerialName("obsolete") OBSOLETE,
  @SerialName("failed") FAILED,
  @SerialName("cancelled") CANCELLED,
}

/**
 * V1 request. [state] is the opaque state the previous answer gave. Field text never crosses: a
 * submission says only whether each field is empty.
 */
@Serializable
internal class SignInScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: SignInScreenAction,
  val usernameEmpty: Boolean = false,
  val passwordEmpty: Boolean = false,
  val job: Long? = null,
  val outcome: SignInScreenOutcome? = null,
)

/** The password field's trailing icon. */
@Serializable
internal enum class SignInPasswordIcon {
  @SerialName("errorInfo") ERROR_INFO,
  @SerialName("visibility") VISIBILITY,
  @SerialName("visibilityOff") VISIBILITY_OFF,
}

/** What the sign-in screen renders. */
@Serializable
internal data class SignInScreenView(
  val showUsernameError: Boolean,
  val showPasswordError: Boolean,
  val passwordHidden: Boolean,
  val progressIndicatorVisible: Boolean,
  val busy: Boolean,
  val passwordIcon: SignInPasswordIcon,
)

/** An effect Android runs. */
@Serializable
internal enum class SignInScreenEffectKind {
  @SerialName("clearFocus") CLEAR_FOCUS,

  /** The view already shows the new visibility; this only orders it among the effects. */
  @SerialName("setProgressIndicatorVisible") SET_PROGRESS_INDICATOR_VISIBLE,
  @SerialName("requestPasswordSignIn") REQUEST_PASSWORD_SIGN_IN,
  @SerialName("requestGuest") REQUEST_GUEST,
  @SerialName("showSignInFailure") SHOW_SIGN_IN_FAILURE,
  @SerialName("openRegistration") OPEN_REGISTRATION,
  @SerialName("navigateWebViewSignIn") NAVIGATE_WEB_VIEW_SIGN_IN,
}

/** One effect; [job] names the job a request starts or a dialog belongs to. */
@Serializable
internal data class SignInScreenEffect(
  val kind: SignInScreenEffectKind,
  val visible: Boolean? = null,
  val job: Long? = null,
)

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class SignInScreenPlan(
  @ByteString val state: ByteArray,
  val view: SignInScreenView,
  val effects: List<SignInScreenEffect>,
)

/** The V1 native call. */
internal typealias SignInScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::sign_in` operation. */
internal val nativeSignInScreen: SignInScreenCall = ::nativeSignInScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planSignInScreen(
  request: SignInScreenRequest,
  nativeCall: SignInScreenCall = nativeSignInScreen,
): SignInScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<SignInScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "SignInScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "signInScreen") {
    "Unexpected sign-in screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing sign-in screen payload" }
  require(plan.effects.all { it.isWellFormed() }) { "Invalid sign-in screen effect" }
  return plan
}

private fun SignInScreenEffect.isWellFormed() =
  when (kind) {
    SignInScreenEffectKind.SET_PROGRESS_INDICATOR_VISIBLE -> visible != null && job == null
    SignInScreenEffectKind.REQUEST_PASSWORD_SIGN_IN,
    SignInScreenEffectKind.REQUEST_GUEST,
    SignInScreenEffectKind.SHOW_SIGN_IN_FAILURE -> visible == null && job != null
    else -> visible == null && job == null
  }

/** V1 `eh_domain::screen::sign_in` operation. */
private external fun nativeSignInScreenV1(request: ByteBuffer, size: Int): ByteArray
