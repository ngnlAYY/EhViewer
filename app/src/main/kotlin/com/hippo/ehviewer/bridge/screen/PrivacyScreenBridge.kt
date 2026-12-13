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
import kotlinx.serialization.encodeToByteArray

/** What happened on the privacy screen, or to an effect Android ran. */
@Serializable
internal enum class PrivacyScreenAction {
  /** The clear search history row. */
  @SerialName("clearTapped") CLEAR_TAPPED,

  /** The user confirmed clearing the search history. */
  @SerialName("clearConfirmed") CLEAR_CONFIRMED,
}

/** V1 request. The screen keeps nothing between taps, so a request is only its action. */
@Serializable
internal class PrivacyScreenRequest(
  @EncodeDefault val version: Int = 1,
  val action: PrivacyScreenAction,
)

/** An effect Android runs, in order. */
@Serializable
internal enum class PrivacyScreenEffect {
  /**
   * Ask whether to clear the search history; report [PrivacyScreenAction.CLEAR_CONFIRMED] if so.
   */
  @SerialName("confirmClear") CONFIRM_CLEAR,

  /** Clear the search history. */
  @SerialName("clearHistory") CLEAR_HISTORY,

  /** Show that the search history was cleared. */
  @SerialName("showCleared") SHOW_CLEARED,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class PrivacyScreenPlan(val effects: List<PrivacyScreenEffect>)

/** The V1 native call. */
internal typealias PrivacyScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::privacy` operation. */
internal val nativePrivacyScreen: PrivacyScreenCall = ::nativePrivacyScreenV1

/** Applies one action and validates the answer's envelope. */
internal fun planPrivacyScreen(
  request: PrivacyScreenRequest,
  nativeCall: PrivacyScreenCall = nativePrivacyScreen,
): PrivacyScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<PrivacyScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "PrivacyScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "privacyScreen") {
    "Unexpected privacy screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  return checkNotNull(envelope.payload) { "Missing privacy screen payload" }
}

/** V1 `eh_domain::screen::privacy` operation. */
private external fun nativePrivacyScreenV1(request: ByteBuffer, size: Int): ByteArray
