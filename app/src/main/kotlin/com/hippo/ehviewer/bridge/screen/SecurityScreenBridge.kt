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

/** What happened to the app lock, or to an effect Android ran. */
@Serializable
internal enum class SecurityScreenAction {
  /** A new lock; the only action without a state. */
  @SerialName("start") START,

  /** The activity resumed. */
  @SerialName("resumed") RESUMED,

  /** The activity paused, or the lock left the composition. */
  @SerialName("paused") PAUSED,

  /** The locked screen's window gained focus. */
  @SerialName("windowFocused") WINDOW_FOCUSED,

  /** The system authentication ended. */
  @SerialName("authenticationFinished") AUTHENTICATION_FINISHED,
}

/**
 * V1 request. [state] is the opaque state the previous answer gave; [security] and [delayMinutes]
 * are the lock preferences, [now] Android's monotonic time in nanoseconds and [succeeded] whether
 * the authentication succeeded. Each action carries only the fields it reads.
 */
@Serializable
internal class SecurityScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: SecurityScreenAction,
  val security: Boolean = false,
  val delayMinutes: Int? = null,
  val now: Long? = null,
  val succeeded: Boolean = false,
)

/** What the app lock renders: whether it covers the app. */
@Serializable internal data class SecurityScreenView(val locked: Boolean)

/** An effect Android runs. */
@Serializable
internal enum class SecurityScreenEffect {
  /** Start the system authentication and report how it ended. */
  @SerialName("launchAuthentication") LAUNCH_AUTHENTICATION,

  /** The authentication failed: report the error. */
  @SerialName("reportError") REPORT_ERROR,
}

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class SecurityScreenPlan(
  @ByteString val state: ByteArray,
  val view: SecurityScreenView,
  val effects: List<SecurityScreenEffect>,
)

/** The V1 native call. */
internal typealias SecurityScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::security` operation. */
internal val nativeSecurityScreen: SecurityScreenCall = ::nativeSecurityScreenV1

/** Applies one action and validates the answer's envelope. */
internal fun planSecurityScreen(
  request: SecurityScreenRequest,
  nativeCall: SecurityScreenCall = nativeSecurityScreen,
): SecurityScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<SecurityScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "SecurityScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "securityScreen") {
    "Unexpected security screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  return checkNotNull(envelope.payload) { "Missing security screen payload" }
}

/** V1 `eh_domain::screen::security` operation. */
private external fun nativeSecurityScreenV1(request: ByteBuffer, size: Int): ByteArray
