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

/** What happened on a gallery list that can be pulled down. */
@Serializable
internal enum class PullAction {
  /** The list shows. */
  @SerialName("pullShown") PULL_SHOWN,

  /** The list was pulled down. */
  @SerialName("pulled") PULLED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class PullRequest(
  @EncodeDefault val version: Int = 1,
  val action: PullAction,
  val settled: Boolean = false,
  val atStart: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class PullEffect {
  /** Let the list be pulled down. */
  @SerialName("offerPull") OFFER_PULL,

  /** Show the refresh indicator. */
  @SerialName("showRefreshing") SHOW_REFRESHING,

  /** Ask the screen to reload the list. */
  @SerialName("reload") RELOAD,

  /** Load again what failed to load. */
  @SerialName("retryFailed") RETRY_FAILED,

  /** Wait for the list's next load state in which neither a reload nor a load before it runs. */
  @SerialName("awaitLoads") AWAIT_LOADS,

  /** Hide the refresh indicator. */
  @SerialName("hideRefreshing") HIDE_REFRESHING,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class PullPlan(val effects: List<PullEffect>)

/** The V1 native call. */
internal typealias ListPullCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::list_pull` operation. */
internal val nativeListPull: ListPullCall = ::nativeListPullV1

/** Plans one step and validates the answer's envelope and effects. */
internal fun planListPull(
  request: PullRequest,
  nativeCall: ListPullCall = nativeListPull,
): List<PullEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<PullPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "ListPull",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "listPull") {
    "Unexpected list pull contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing list pull payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated list pull effect" }
  return effects
}

/** V1 `eh_domain::screen::list_pull` operation. */
private external fun nativeListPullV1(request: ByteBuffer, size: Int): ByteArray
