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

/** What happened to the download location, or to an effect Android ran. */
@Serializable
internal enum class DownloadScreenAction {
  /** The download location row. */
  @SerialName("locationTapped") LOCATION_TAPPED,

  /** The default directory was removed if empty, with whether it was kept and is the location. */
  @SerialName("defaultDirectoryCleared") DEFAULT_DIRECTORY_CLEARED,

  /** The warning's "pick a new location". */
  @SerialName("newLocationChosen") NEW_LOCATION_CHOSEN,

  /** The warning's other button, with whether the location is the default directory. */
  @SerialName("warningCancelled") WARNING_CANCELLED,

  /** No system picker exists, with whether Android is older than 10. */
  @SerialName("pickerMissing") PICKER_MISSING,

  /** The storage permission was answered. */
  @SerialName("permissionAnswered") PERMISSION_ANSWERED,

  /** Using the app directory ended. */
  @SerialName("appDirectoryUsed") APP_DIRECTORY_USED,

  /** The picker closed, with whether it returned a tree. */
  @SerialName("treePicked") TREE_PICKED,

  /** Using the picked tree ended. */
  @SerialName("treeUsed") TREE_USED,
}

/**
 * V1 request: the action and the facts it carries. [kept] says the default directory holds files,
 * [atDefault] that the location is that directory, [legacy] that Android is older than 10,
 * [granted] that storage access was granted, [picked] that the picker returned a tree, and
 * [succeeded] that a directory became the location. Each action carries only the facts it reads.
 */
@Serializable
internal class DownloadScreenRequest(
  @EncodeDefault val version: Int = 1,
  val action: DownloadScreenAction,
  val kept: Boolean = false,
  val atDefault: Boolean = false,
  val legacy: Boolean = false,
  val granted: Boolean = false,
  val picked: Boolean = false,
  val succeeded: Boolean = false,
)

/** What Android runs. */
@Serializable
internal enum class DownloadScreenEffectKind {
  /**
   * Remove the default directory if empty; report [DownloadScreenAction.DEFAULT_DIRECTORY_CLEARED].
   */
  @SerialName("clearDefaultDirectory") CLEAR_DEFAULT_DIRECTORY,

  /**
   * Warn that the default directory is not empty, offering a reset when
   * [DownloadScreenEffect.reset].
   */
  @SerialName("warnNotEmpty") WARN_NOT_EMPTY,

  /** Open the system picker; report [DownloadScreenAction.PICKER_MISSING] without one. */
  @SerialName("pickDirectory") PICK_DIRECTORY,

  /** Ask for storage access; report [DownloadScreenAction.PERMISSION_ANSWERED]. */
  @SerialName("requestStoragePermission") REQUEST_STORAGE_PERMISSION,

  /** Make the app directory the location; report [DownloadScreenAction.APP_DIRECTORY_USED]. */
  @SerialName("useAppDirectory") USE_APP_DIRECTORY,

  /** Make the picked tree the location; report [DownloadScreenAction.TREE_USED]. */
  @SerialName("useTree") USE_TREE,

  /** Release the persisted document permissions. */
  @SerialName("releasePermissions") RELEASE_PERMISSIONS,

  /** Make the default directory the location. */
  @SerialName("useDefaultDirectory") USE_DEFAULT_DIRECTORY,

  /** Say the download location is unavailable. */
  @SerialName("showCannotGetLocation") SHOW_CANNOT_GET_LOCATION,
}

/** One effect: the warning says whether it offers a [reset]. */
@Serializable
internal data class DownloadScreenEffect(
  val kind: DownloadScreenEffectKind,
  val reset: Boolean = false,
) {
  /** Whether only the warning offers a reset. */
  val hasValidShape
    get() = kind == DownloadScreenEffectKind.WARN_NOT_EMPTY || !reset
}

/** V1 answer: the effects to run in order. */
@Serializable internal class DownloadScreenPlan(val effects: List<DownloadScreenEffect>)

/** The V1 native call. */
internal typealias DownloadScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::download` operation. */
internal val nativeDownloadScreen: DownloadScreenCall = ::nativeDownloadScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planDownloadScreen(
  request: DownloadScreenRequest,
  nativeCall: DownloadScreenCall = nativeDownloadScreen,
): List<DownloadScreenEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<DownloadScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "DownloadScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "downloadScreen") {
    "Unexpected download screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing download screen payload" }
  require(plan.effects.all { it.hasValidShape }) { "Invalid download screen effect" }
  return plan.effects
}

/** V1 `eh_domain::screen::download` operation. */
private external fun nativeDownloadScreenV1(request: ByteBuffer, size: Int): ByteArray
