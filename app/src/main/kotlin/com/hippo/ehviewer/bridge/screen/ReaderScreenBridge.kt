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

/** What happened in the reader, or to an effect Android ran. */
@Serializable
internal enum class ReaderScreenAction {
  /** The first pages show, with the overlay's settings. */
  @SerialName("opened") OPENED,

  /** The password dialog's button, with whether the text is blank. */
  @SerialName("passwordEntered") PASSWORD_ENTERED,

  /** The archive tried the password, with whether it accepted it. */
  @SerialName("passwordTried") PASSWORD_TRIED,

  /** The password dialog was dismissed. */
  @SerialName("passwordDismissed") PASSWORD_DISMISSED,
}

/**
 * V1 request: the first pages carry whether the user is [newUser] and whether the overlay shows
 * [onStart]; an entered password says only whether it is [blank], and a tried one whether the
 * archive [accepted] it. Each action carries only the flags it reads.
 */
@Serializable
internal class ReaderScreenRequest(
  @EncodeDefault val version: Int = 1,
  val action: ReaderScreenAction,
  val newUser: Boolean = false,
  val onStart: Boolean = false,
  val blank: Boolean = false,
  val accepted: Boolean = false,
)

/** What Android runs. */
@Serializable
internal enum class ReaderScreenEffect {
  /** Show the navigation overlay over the first pages. */
  @SerialName("showOverlay") SHOW_OVERLAY,

  /** Forget that the user is new. */
  @SerialName("forgetNewUser") FORGET_NEW_USER,

  /** Say the password cannot be empty and keep the dialog open. */
  @SerialName("rejectEmpty") REJECT_EMPTY,

  /** Let the archive try the password; report [ReaderScreenAction.PASSWORD_TRIED]. */
  @SerialName("tryPassword") TRY_PASSWORD,

  /** Say the password is wrong and keep the dialog open. */
  @SerialName("rejectWrong") REJECT_WRONG,

  /** Leave the reader. */
  @SerialName("leave") LEAVE,
}

/** V1 answer: the effects to run in order; none accepts a tried password. */
@Serializable internal class ReaderScreenPlan(val effects: List<ReaderScreenEffect>)

/** The V1 native call. */
internal typealias ReaderScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::reader` operation. */
internal val nativeReaderScreen: ReaderScreenCall = ::nativeReaderScreenV1

/** The effects each action may answer with. */
private fun ReaderScreenAction.allows(effect: ReaderScreenEffect) =
  when (this) {
    ReaderScreenAction.OPENED ->
      effect == ReaderScreenEffect.SHOW_OVERLAY || effect == ReaderScreenEffect.FORGET_NEW_USER
    ReaderScreenAction.PASSWORD_ENTERED ->
      effect == ReaderScreenEffect.REJECT_EMPTY || effect == ReaderScreenEffect.TRY_PASSWORD
    ReaderScreenAction.PASSWORD_TRIED -> effect == ReaderScreenEffect.REJECT_WRONG
    ReaderScreenAction.PASSWORD_DISMISSED -> effect == ReaderScreenEffect.LEAVE
  }

/** Applies one action and validates the answer's envelope and effects. */
internal fun planReaderScreen(
  request: ReaderScreenRequest,
  nativeCall: ReaderScreenCall = nativeReaderScreen,
): List<ReaderScreenEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ReaderScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ReaderScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "readerScreen") {
    "Unexpected reader screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing reader screen payload" }.effects
  require(effects.all(request.action::allows) && effects.distinct().size == effects.size) {
    "Invalid reader screen effects"
  }
  return effects
}

/** V1 `eh_domain::screen::reader` operation. */
private external fun nativeReaderScreenV1(request: ByteBuffer, size: Int): ByteArray
