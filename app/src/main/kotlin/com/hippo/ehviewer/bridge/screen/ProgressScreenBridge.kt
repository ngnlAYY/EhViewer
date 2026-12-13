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

/** What happened on the progress screen, or to an effect Android ran. */
@Serializable
internal enum class ProgressScreenAction {
  /** A new screen for a link; the only action without a state. */
  @SerialName("start") START,

  /** Android recreated the screen from its saved state. */
  @SerialName("restore") RESTORE,

  /** The screen entered the composition, where the original's effect starts. */
  @SerialName("launched") LAUNCHED,

  /** The shown error was clicked. */
  @SerialName("retry") RETRY,
  @SerialName("tokenCompleted") TOKEN_COMPLETED,
}

/** How a token request ended. */
@Serializable
internal enum class ProgressScreenOutcome {
  @SerialName("accepted") ACCEPTED,
  @SerialName("failed") FAILED,
  @SerialName("cancelled") CANCELLED,
}

/**
 * V1 request. [state] is the opaque state the previous answer gave. [message] is the text an
 * invalid link shows, or a failed request's error text; [messageBlank] says whether Kotlin finds it
 * blank.
 */
@Serializable
internal class ProgressScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: ProgressScreenAction,
  val gid: Long? = null,
  val token: String? = null,
  val page: Int? = null,
  val message: String? = null,
  val messageBlank: Boolean = false,
  val job: Long? = null,
  val outcome: ProgressScreenOutcome? = null,
)

/** What the progress screen renders: the error a click retries, or else the spinner. */
@Serializable internal data class ProgressScreenView(val error: String? = null)

/** An effect Android runs. */
@Serializable
internal enum class ProgressScreenEffectKind {
  @SerialName("requestToken") REQUEST_TOKEN,
  @SerialName("openGallery") OPEN_GALLERY,
}

/** One effect; [job] names the token request it starts or uses. */
@Serializable
internal data class ProgressScreenEffect(val kind: ProgressScreenEffectKind, val job: Long)

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class ProgressScreenPlan(
  @ByteString val state: ByteArray,
  val view: ProgressScreenView,
  val effects: List<ProgressScreenEffect>,
)

/** The V1 native call. */
internal typealias ProgressScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::progress` operation. */
internal val nativeProgressScreen: ProgressScreenCall = ::nativeProgressScreenV1

/** Applies one action and validates the answer's envelope. */
internal fun planProgressScreen(
  request: ProgressScreenRequest,
  nativeCall: ProgressScreenCall = nativeProgressScreen,
): ProgressScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ProgressScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ProgressScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "progressScreen") {
    "Unexpected progress screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  return checkNotNull(envelope.payload) { "Missing progress screen payload" }
}

/** V1 `eh_domain::screen::progress` operation. */
private external fun nativeProgressScreenV1(request: ByteBuffer, size: Int): ByteArray
