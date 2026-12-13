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

/** What happened on the advanced screen, or to an effect Android ran. */
@Serializable
internal enum class AdvancedScreenAction {
  /** The picker for the log dump closed, with whether it returned a document. */
  @SerialName("logPicked") LOG_PICKED,

  /** The log dump ended, with whether it worked. */
  @SerialName("logDumped") LOG_DUMPED,

  /** The picker for the export closed. */
  @SerialName("exportPicked") EXPORT_PICKED,

  /** The export ended. */
  @SerialName("exported") EXPORTED,

  /** The picker for the import closed. */
  @SerialName("importPicked") IMPORT_PICKED,

  /** The import ended. */
  @SerialName("imported") IMPORTED,

  /** The favourites backup row. */
  @SerialName("backupTapped") BACKUP_TAPPED,

  /** A favourites page loaded. */
  @SerialName("favoritesLoaded") FAVORITES_LOADED,

  /** A backup step failed. */
  @SerialName("backupFailed") BACKUP_FAILED,
}

/**
 * V1 request. [state] is the opaque backup state the previous answer gave; [picked] says whether a
 * picker returned a document and [succeeded] whether a step worked; a loaded favourites page gives
 * its gallery [count], its per-slot [counts] and whether another page follows ([hasNext]). Each
 * action carries only the fields it reads.
 */
@Serializable
internal class AdvancedScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: AdvancedScreenAction,
  val picked: Boolean = false,
  val succeeded: Boolean = false,
  val count: Int? = null,
  val counts: List<Int> = emptyList(),
  val hasNext: Boolean = false,
)

/** What Android runs. */
@Serializable
internal enum class AdvancedScreenEffectKind {
  /** Write the logs to the picked document; report [AdvancedScreenAction.LOG_DUMPED]. */
  @SerialName("dumpLog") DUMP_LOG,

  /** Show where the logs went. */
  @SerialName("showLogDumped") SHOW_LOG_DUMPED,

  /** Show that the log dump failed. */
  @SerialName("showLogDumpFailed") SHOW_LOG_DUMP_FAILED,

  /** Export the database to the picked document; report [AdvancedScreenAction.EXPORTED]. */
  @SerialName("exportDatabase") EXPORT_DATABASE,

  /** Show where the database went. */
  @SerialName("showExported") SHOW_EXPORTED,

  /** Show that the export failed. */
  @SerialName("showExportFailed") SHOW_EXPORT_FAILED,

  /** Import the picked document; report [AdvancedScreenAction.IMPORTED]. */
  @SerialName("importDatabase") IMPORT_DATABASE,

  /** Show that the import worked. */
  @SerialName("showImported") SHOW_IMPORTED,

  /** Show that the document could not be read. */
  @SerialName("showImportFailed") SHOW_IMPORT_FAILED,

  /** Load the first favourites page; report [AdvancedScreenAction.FAVORITES_LOADED]. */
  @SerialName("loadFavorites") LOAD_FAVORITES,

  /** Store the loaded page as local favourites. */
  @SerialName("storeFavorites") STORE_FAVORITES,

  /** Show how many galleries were stored of the total. */
  @SerialName("showBackupProgress") SHOW_BACKUP_PROGRESS,

  /** Wait the download delay. */
  @SerialName("waitDownloadDelay") WAIT_DOWNLOAD_DELAY,

  /** Load the page after the loaded one; report [AdvancedScreenAction.FAVORITES_LOADED]. */
  @SerialName("loadNextFavorites") LOAD_NEXT_FAVORITES,

  /** Show that there was nothing to back up. */
  @SerialName("showBackupNothing") SHOW_BACKUP_NOTHING,

  /** Show that the backup worked. */
  @SerialName("showBackupSucceeded") SHOW_BACKUP_SUCCEEDED,

  /** Show that the backup failed. */
  @SerialName("showBackupFailed") SHOW_BACKUP_FAILED,
}

/** One effect: for the backup's progress, the galleries [received] so far of the [total]. */
@Serializable
internal data class AdvancedScreenEffect(
  val kind: AdvancedScreenEffectKind,
  val received: Int? = null,
  val total: Int? = null,
) {
  /** Whether only the progress carries both numbers. */
  val hasValidShape
    get() =
      if (kind == AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS) {
        received != null && total != null
      } else {
        received == null && total == null
      }
}

/** V1 answer: the backup's state for the page it loads, and the effects to run in order. */
@Serializable
internal class AdvancedScreenPlan(
  @ByteString val state: ByteArray? = null,
  val effects: List<AdvancedScreenEffect>,
)

/** The V1 native call. */
internal typealias AdvancedScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::advanced` operation. */
internal val nativeAdvancedScreen: AdvancedScreenCall = ::nativeAdvancedScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planAdvancedScreen(
  request: AdvancedScreenRequest,
  nativeCall: AdvancedScreenCall = nativeAdvancedScreen,
): AdvancedScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<AdvancedScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "AdvancedScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "advancedScreen") {
    "Unexpected advanced screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing advanced screen payload" }
  require(plan.effects.all { it.hasValidShape }) { "Invalid advanced screen effect" }
  return plan
}

/** V1 `eh_domain::screen::advanced` operation. */
private external fun nativeAdvancedScreenV1(request: ByteBuffer, size: Int): ByteArray
