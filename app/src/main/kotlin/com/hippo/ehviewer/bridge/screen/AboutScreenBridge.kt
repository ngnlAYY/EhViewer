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

/** What happened on the about screen, or to an effect Android ran. */
@Serializable
internal enum class AboutScreenAction {
  /** The check for updates row. */
  @SerialName("checkTapped") CHECK_TAPPED,

  /** A check ended, with whether it found a release. */
  @SerialName("checkFinished") CHECK_FINISHED,

  /** The user accepted the release, with the backup preference. */
  @SerialName("updateConfirmed") UPDATE_CONFIRMED,

  /** A step failed. */
  @SerialName("failed") FAILED,
}

/**
 * V1 request: whether a finished check [found] a release, and whether to [backup] the database
 * before downloading the accepted one. Each action carries only the flag it reads.
 */
@Serializable
internal class AboutScreenRequest(
  @EncodeDefault val version: Int = 1,
  val action: AboutScreenAction,
  val found: Boolean = false,
  val backup: Boolean = false,
)

/** What Android runs. */
@Serializable
internal enum class AboutScreenEffectKind {
  /**
   * Check for a release, ignoring the interval when forced; report
   * [AboutScreenAction.CHECK_FINISHED].
   */
  @SerialName("checkForUpdate") CHECK_FOR_UPDATE,

  /**
   * Show the release and ask whether to download it; report [AboutScreenAction.UPDATE_CONFIRMED].
   */
  @SerialName("confirmUpdate") CONFIRM_UPDATE,

  /** Show that the app is up to date. */
  @SerialName("showLatest") SHOW_LATEST,

  /** Show the failure. */
  @SerialName("showFailed") SHOW_FAILED,

  /** Export the database next to the downloads. */
  @SerialName("backupDatabase") BACKUP_DATABASE,

  /** Download the release's package. */
  @SerialName("downloadUpdate") DOWNLOAD_UPDATE,

  /** Install the downloaded package. */
  @SerialName("installUpdate") INSTALL_UPDATE,
}

/** One effect: whether a check ignores the interval ([force]). */
@Serializable
internal data class AboutScreenEffect(val kind: AboutScreenEffectKind, val force: Boolean = false) {
  /** Whether only a check carries [force]. */
  val hasValidShape
    get() = kind == AboutScreenEffectKind.CHECK_FOR_UPDATE || !force
}

/** V1 answer: the effects to run in order. */
@Serializable internal class AboutScreenPlan(val effects: List<AboutScreenEffect>)

/** The V1 native call. */
internal typealias AboutScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::about` operation. */
internal val nativeAboutScreen: AboutScreenCall = ::nativeAboutScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planAboutScreen(
  request: AboutScreenRequest,
  nativeCall: AboutScreenCall = nativeAboutScreen,
): AboutScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<AboutScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "AboutScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "aboutScreen") {
    "Unexpected about screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing about screen payload" }
  require(plan.effects.all { it.hasValidShape }) { "Invalid about screen effect" }
  return plan
}

/** V1 `eh_domain::screen::about` operation. */
private external fun nativeAboutScreenV1(request: ByteBuffer, size: Int): ByteArray
