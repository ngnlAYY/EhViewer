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

/** What happened to a page's action, or to an effect Android ran. */
@Serializable
internal enum class PageActionsAction {
  /** The sheet's share item. */
  @SerialName("shareTapped") SHARE_TAPPED,

  /** The page was copied for a share, with whether it belongs to a gallery. */
  @SerialName("shareImageProvided") SHARE_IMAGE_PROVIDED,

  /** No app can take the share. */
  @SerialName("chooserMissing") CHOOSER_MISSING,

  /** The sheet's copy item. */
  @SerialName("copyTapped") COPY_TAPPED,

  /** The page was copied for the clipboard, with whether Android is older than 13. */
  @SerialName("copyImageProvided") COPY_IMAGE_PROVIDED,

  /** The sheet's save item, with whether Android is 10 or later. */
  @SerialName("saveTapped") SAVE_TAPPED,

  /** Storage access was answered. */
  @SerialName("permissionAnswered") PERMISSION_ANSWERED,

  /** The page was named for the pictures directory. */
  @SerialName("imageNamed") IMAGE_NAMED,

  /** The pictures directory was prepared. */
  @SerialName("picturesDirectoryPrepared") PICTURES_DIRECTORY_PREPARED,

  /** The image was added to the pictures directory. */
  @SerialName("imageInserted") IMAGE_INSERTED,

  /** The page was written to the added image. */
  @SerialName("imageWritten") IMAGE_WRITTEN,

  /** The sheet's save-to item. */
  @SerialName("saveToTapped") SAVE_TO_TAPPED,

  /** The page was named for a document. */
  @SerialName("documentNamed") DOCUMENT_NAMED,

  /** The document picker closed. */
  @SerialName("documentPicked") DOCUMENT_PICKED,

  /** Picking or writing the document failed. */
  @SerialName("saveToFailed") SAVE_TO_FAILED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class PageActionsRequest(
  @EncodeDefault val version: Int = 1,
  val action: PageActionsAction,
  val provided: Boolean = false,
  val gallery: Boolean = false,
  val announce: Boolean = false,
  val scoped: Boolean = false,
  val granted: Boolean = false,
  val named: Boolean = false,
  val ready: Boolean = false,
  val inserted: Boolean = false,
  val written: Boolean = false,
  val picked: Boolean = false,
)

/** What Android runs. */
@Serializable
internal enum class PageActionsEffectKind {
  /** Copy the page to the shared temporary directory. */
  @SerialName("provideImage") PROVIDE_IMAGE,

  /** Open the chooser, with the gallery's address when [PageActionsEffect.galleryUrl]. */
  @SerialName("share") SHARE,

  /** Put the copy on the clipboard. */
  @SerialName("copyToClipboard") COPY_TO_CLIPBOARD,

  /** Say the image was copied. */
  @SerialName("showCopied") SHOW_COPIED,

  /** Say the image cannot be saved. */
  @SerialName("showCannotSave") SHOW_CANNOT_SAVE,

  /** Say no app can take the image. */
  @SerialName("showNoActivity") SHOW_NO_ACTIVITY,

  /** Ask for storage access. */
  @SerialName("requestStoragePermission") REQUEST_STORAGE_PERMISSION,

  /** Say storage access was denied. */
  @SerialName("showPermissionDenied") SHOW_PERMISSION_DENIED,

  /** Name the page. */
  @SerialName("nameImage") NAME_IMAGE,

  /** Prepare the pictures directory. */
  @SerialName("preparePicturesDirectory") PREPARE_PICTURES_DIRECTORY,

  /** Add the image to the pictures directory, [PageActionsEffect.pending] until written. */
  @SerialName("insertImage") INSERT_IMAGE,

  /** Write the page to the added image. */
  @SerialName("writeImage") WRITE_IMAGE,

  /** Remove the added image. */
  @SerialName("deleteImage") DELETE_IMAGE,

  /** Publish the written image. */
  @SerialName("publishImage") PUBLISH_IMAGE,

  /** Say where the image was saved. */
  @SerialName("showSaved") SHOW_SAVED,

  /** Open the document picker. */
  @SerialName("pickDocument") PICK_DOCUMENT,

  /** Write the page to the picked document. */
  @SerialName("writeDocument") WRITE_DOCUMENT,
}

/** One effect. */
@Serializable
internal data class PageActionsEffect(
  val kind: PageActionsEffectKind,
  val galleryUrl: Boolean = false,
  val pending: Boolean = false,
) {
  /** Whether only a share carries the address, and only an insert stays pending. */
  val hasValidShape
    get() =
      (kind == PageActionsEffectKind.SHARE || !galleryUrl) &&
        (kind == PageActionsEffectKind.INSERT_IMAGE || !pending)
}

/** V1 answer: the effects to run in order. */
@Serializable internal class PageActionsPlan(val effects: List<PageActionsEffect>)

/** The V1 native call. */
internal typealias PageActionsCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::page_actions` operation. */
internal val nativePageActions: PageActionsCall = ::nativePageActionsV1

/** Applies one step and validates the answer's envelope and effects. */
internal fun planPageActions(
  request: PageActionsRequest,
  nativeCall: PageActionsCall = nativePageActions,
): List<PageActionsEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<PageActionsPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "PageActions",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "pageActions") {
    "Unexpected page actions contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing page actions payload" }.effects
  require(effects.all(PageActionsEffect::hasValidShape)) { "Invalid page actions effect" }
  return effects
}

/** V1 `eh_domain::screen::page_actions` operation. */
private external fun nativePageActionsV1(request: ByteBuffer, size: Int): ByteArray
