@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.client.parser.Funds
import com.hippo.ehviewer.client.parser.Limits
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** What happened to the account button, or to an effect Android ran. */
@Serializable
internal enum class ImageLimitsAction {
  /** The signed-in button. */
  @SerialName("tapped") TAPPED,

  /** The guest button. */
  @SerialName("guestTapped") GUEST_TAPPED,

  /** A refresh reached the shared limits, with whether the shown answer is a failure. */
  @SerialName("refreshStarted") REFRESH_STARTED,

  /** The limits loaded. */
  @SerialName("fetched") FETCHED,

  /** The dialog's reset button. */
  @SerialName("resetTapped") RESET_TAPPED,
}

/**
 * V1 request: a refresh says whether the shown answer [failed]; loaded limits carry their [limits]
 * and [funds]. Each action carries only the facts it reads.
 */
@Serializable
internal class ImageLimitsRequest(
  @EncodeDefault val version: Int = 1,
  val action: ImageLimitsAction,
  val failed: Boolean = false,
  val limits: Limits? = null,
  val funds: Funds? = null,
)

/** What Android runs. */
@Serializable
internal enum class ImageLimitsEffectKind {
  /** Ask the shared limits to refresh. */
  @SerialName("refreshLimits") REFRESH_LIMITS,

  /** Show the limits dialog until it is dismissed. */
  @SerialName("showLimits") SHOW_LIMITS,

  /** Drop the shown answer, so the dialog shows the spinner. */
  @SerialName("clearLimits") CLEAR_LIMITS,

  /** Load the limits and funds; report [ImageLimitsAction.FETCHED], or keep the failure's text. */
  @SerialName("fetchLimits") FETCH_LIMITS,

  /** Pay for a reset of the limits. */
  @SerialName("resetLimits") RESET_LIMITS,

  /** Ask whether to sign in; ends the steps when dismissed. */
  @SerialName("confirmSignIn") CONFIRM_SIGN_IN,

  /** Sign out, which leads to the sign-in screen. */
  @SerialName("signOut") SIGN_OUT,
}

/** What the dialog says about the limits. */
@Serializable
internal enum class LimitsSummary {
  /** The maximum is -1. */
  @SerialName("restricted") RESTRICTED,

  /** The maximum is 0. */
  @SerialName("normal") NORMAL,

  /** The images viewed of the maximum. */
  @SerialName("count") COUNT,
}

/**
 * What the dialog renders for loaded limits. Not a data class: each load is a new answer, which the
 * dialog stops dimming, even when its numbers did not change.
 */
@Serializable
internal class ImageLimitsView(
  val meter: Boolean,
  val summary: LimitsSummary,
  val current: Int,
  val maximum: Int,
  val gp: Int,
  val credit: Int,
  val resetCost: Int? = null,
) {
  /** Whether a meter shows only with a count and a reset only when it costs anything. */
  val hasValidShape
    get() = (summary == LimitsSummary.COUNT || !meter) && (resetCost == null || resetCost > 0)
}

/** V1 answer: the effects to run in order, and what loaded limits render. */
@Serializable
internal class ImageLimitsPlan(
  val effects: List<ImageLimitsEffectKind>,
  val view: ImageLimitsView? = null,
)

/** The V1 native call. */
internal typealias ImageLimitsCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::image_limits` operation. */
internal val nativeImageLimits: ImageLimitsCall = ::nativeImageLimitsV1

/** Applies one action and validates the answer's envelope and view. */
internal fun planImageLimits(
  request: ImageLimitsRequest,
  nativeCall: ImageLimitsCall = nativeImageLimits,
): ImageLimitsPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ImageLimitsPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ImageLimits",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "imageLimits") {
    "Unexpected image limits contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing image limits payload" }
  require(
    (plan.view == null) == (request.action != ImageLimitsAction.FETCHED) &&
      plan.view?.hasValidShape != false
  ) {
    "Invalid image limits view"
  }
  return plan
}

/** V1 `eh_domain::screen::image_limits` operation. */
private external fun nativeImageLimitsV1(request: ByteBuffer, size: Int): ByteArray
