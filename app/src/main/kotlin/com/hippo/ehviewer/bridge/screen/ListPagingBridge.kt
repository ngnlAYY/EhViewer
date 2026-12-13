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

/** The paging library's kinds of load. */
@Serializable
internal enum class ListLoad {
  /** The first load, or a reload. */
  @SerialName("refresh") REFRESH,

  /** A load before the first page loaded. */
  @SerialName("prepend") PREPEND,

  /** A load after the last page loaded. */
  @SerialName("append") APPEND,
}

/** V1 request: the kind of load, whether it has a key and whether the list is paged by number. */
@Serializable
internal class ListPagingRequest(
  @EncodeDefault val version: Int = 1,
  val load: ListLoad,
  val keyed: Boolean = false,
  val numbered: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class ListPagingEffect {
  /** Move the query to the page the key numbers. */
  @SerialName("goToPage") GO_TO_PAGE,

  /** Move the query to the galleries before the key. */
  @SerialName("indexBefore") INDEX_BEFORE,

  /** Move the query to the galleries after the key. */
  @SerialName("indexAfter") INDEX_AFTER,

  /** Load the query's page; the pages around it are its neighbours by number. */
  @SerialName("loadNumberedPage") LOAD_NUMBERED_PAGE,

  /** Load the query's page; the pages around it are the ones it links to. */
  @SerialName("loadLinkedPage") LOAD_LINKED_PAGE,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class ListPagingPlan(val effects: List<ListPagingEffect>)

/** The V1 native call. */
internal typealias ListPagingCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::list_paging` operation. */
internal val nativeListPaging: ListPagingCall = ::nativeListPagingV1

/** Plans one load and validates the answer's envelope and effects. */
internal fun planListPaging(
  request: ListPagingRequest,
  nativeCall: ListPagingCall = nativeListPaging,
): List<ListPagingEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ListPagingPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ListPaging",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "listPaging") {
    "Unexpected list paging contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing list paging payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated list paging effect" }
  return effects
}

/** V1 `eh_domain::screen::list_paging` operation. */
private external fun nativeListPagingV1(request: ByteBuffer, size: Int): ByteArray
