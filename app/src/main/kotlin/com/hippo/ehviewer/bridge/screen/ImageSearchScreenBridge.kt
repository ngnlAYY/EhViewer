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

/** What happened on the image search screen, or to an effect Android ran. */
@Serializable
internal enum class ImageSearchScreenAction {
  /** A new screen; the only action without a state. */
  @SerialName("start") START,

  /** Android recreated the screen from its saved state. */
  @SerialName("restore") RESTORE,
  @SerialName("selectImage") SELECT_IMAGE,

  /** The photo picker closed; the request's image is what it returned. */
  @SerialName("imagePicked") IMAGE_PICKED,
  @SerialName("search") SEARCH,
}

/** V1 request. [state] is the opaque state the previous answer gave; [image] a picked `Uri`. */
@Serializable
internal class ImageSearchScreenRequest(
  @EncodeDefault val version: Int = 1,
  @ByteString val state: ByteArray? = null,
  val action: ImageSearchScreenAction,
  val image: String? = null,
)

/** What the image search screen renders: the picked image's `Uri`, if any. */
@Serializable internal data class ImageSearchScreenView(val image: String? = null)

/** An effect Android runs. */
@Serializable
internal enum class ImageSearchScreenEffectKind {
  @SerialName("pickImage") PICK_IMAGE,
  @SerialName("showSelectImageFirst") SHOW_SELECT_IMAGE_FIRST,
  @SerialName("searchImage") SEARCH_IMAGE,
}

/** One effect; [image] is the image a search uses. */
@Serializable
internal data class ImageSearchScreenEffect(
  val kind: ImageSearchScreenEffectKind,
  val image: String? = null,
)

/** V1 answer: the next state, what to render and the effects to run in order. */
@Serializable
internal class ImageSearchScreenPlan(
  @ByteString val state: ByteArray,
  val view: ImageSearchScreenView,
  val effects: List<ImageSearchScreenEffect>,
)

/** The V1 native call. */
internal typealias ImageSearchScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::image_search` operation. */
internal val nativeImageSearchScreen: ImageSearchScreenCall = ::nativeImageSearchScreenV1

/** Applies one action and validates the answer's envelope and effect shapes. */
internal fun planImageSearchScreen(
  request: ImageSearchScreenRequest,
  nativeCall: ImageSearchScreenCall = nativeImageSearchScreen,
): ImageSearchScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ImageSearchScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ImageSearchScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "imageSearchScreen") {
    "Unexpected image search screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing image search screen payload" }
  require(
    plan.effects.all { (it.kind == ImageSearchScreenEffectKind.SEARCH_IMAGE) == (it.image != null) }
  ) {
    "Invalid image search screen effect"
  }
  return plan
}

/** V1 `eh_domain::screen::image_search` operation. */
private external fun nativeImageSearchScreenV1(request: ByteBuffer, size: Int): ByteArray
