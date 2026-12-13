@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.gallery.GalleryUrlSite
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** V1 operations owned by `eh_net::engine_decision`. */
@Serializable
internal enum class EngineDecisionKind {
  @SerialName("response") RESPONSE,
  @SerialName("originalImage") ORIGINAL_IMAGE,
  @SerialName("torrentKey") TORRENT_KEY,
  @SerialName("archiveList") ARCHIVE_LIST,
  @SerialName("favoriteCategory") FAVORITE_CATEGORY,
  @SerialName("favoritePacing") FAVORITE_PACING,
}

/** What `EhEngine` does next. */
@Serializable
internal enum class EngineOutcome {
  @SerialName("parse") PARSE,
  @SerialName("notLoggedIn") NOT_LOGGED_IN,
  @SerialName("location") LOCATION,
  @SerialName("insufficientGp") INSUFFICIENT_GP,
  @SerialName("missingLocation") MISSING_LOCATION,
  @SerialName("fetch") FETCH,
  @SerialName("skip") SKIP,
  @SerialName("valid") VALID,
  @SerialName("invalid") INVALID,
}

/**
 * V1 request: the facts one decision needs.
 *
 * @property firstSegment [EngineDecisionKind.RESPONSE]: the final URL's first `Url.segments` entry.
 * @property location [EngineDecisionKind.ORIGINAL_IMAGE]: the `Location` header.
 * @property locationFirstSegment [EngineDecisionKind.ORIGINAL_IMAGE]: the first `Url.segments`
 *   entry of [location].
 * @property userId [EngineDecisionKind.TORRENT_KEY]: the signed-in member id.
 * @property site [EngineDecisionKind.ARCHIVE_LIST]: the gallery site setting.
 * @property category [EngineDecisionKind.FAVORITE_CATEGORY]: the destination category.
 */
@Serializable
internal data class EngineDecisionRequest(
  @EncodeDefault val version: Int = 1,
  val kind: EngineDecisionKind,
  val firstSegment: String? = null,
  val location: String? = null,
  val locationFirstSegment: String? = null,
  val userId: String? = null,
  val site: GalleryUrlSite? = null,
  val category: Int? = null,
)

/**
 * V1 result.
 *
 * @property text The torrent key's prefix for [EngineOutcome.FETCH], or the message for
 *   [EngineOutcome.INVALID].
 * @property millis [EngineDecisionKind.FAVORITE_PACING]: the pause, in milliseconds.
 */
@Serializable
internal data class EngineDecision(
  val kind: EngineDecisionKind,
  val outcome: EngineOutcome? = null,
  val text: String? = null,
  val millis: Long? = null,
)

/** Makes one `EhEngine` decision and validates its envelope. */
internal fun decideEngine(
  request: EngineDecisionRequest,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): EngineDecision {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<EngineDecision>>(
      rustCbor.encodeToByteArray(request),
      operation = "EngineDecision",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "engineDecision") {
    "Unexpected engine decision contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val decision = checkNotNull(envelope.payload) { "Missing engine decision payload" }
  require(decision.kind == request.kind) { "Invalid engine decision result" }
  return decision
}

private fun EngineDecision.outcomeIn(vararg allowed: EngineOutcome): EngineOutcome {
  val outcome = outcome
  require(outcome != null && outcome in allowed) { "Unexpected engine decision outcome: $outcome" }
  return outcome
}

/**
 * [EngineOutcome.PARSE], or [EngineOutcome.NOT_LOGGED_IN] for a response on the login bounce.
 *
 * @param firstSegment The final URL's first `Url.segments` entry.
 */
internal fun decideResponse(
  firstSegment: String?,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): EngineOutcome =
  decideEngine(
      EngineDecisionRequest(kind = EngineDecisionKind.RESPONSE, firstSegment = firstSegment),
      nativeCall,
    )
    .outcomeIn(EngineOutcome.PARSE, EngineOutcome.NOT_LOGGED_IN)

/**
 * What the original-image response's [location] means: [EngineOutcome.LOCATION],
 * [EngineOutcome.INSUFFICIENT_GP] or [EngineOutcome.MISSING_LOCATION].
 */
internal fun decideOriginalImage(
  location: String?,
  locationFirstSegment: String?,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): EngineOutcome =
  decideEngine(
      EngineDecisionRequest(
        kind = EngineDecisionKind.ORIGINAL_IMAGE,
        location = location,
        locationFirstSegment = locationFirstSegment,
      ),
      nativeCall,
    )
    .outcomeIn(
      EngineOutcome.LOCATION,
      EngineOutcome.INSUFFICIENT_GP,
      EngineOutcome.MISSING_LOCATION,
    )

/** The torrent key's prefix for the member [userId], or null when no one is signed in. */
internal fun torrentKeyPrefix(
  userId: String?,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): String? {
  val decision =
    decideEngine(
      EngineDecisionRequest(kind = EngineDecisionKind.TORRENT_KEY, userId = userId),
      nativeCall,
    )
  return when (decision.outcomeIn(EngineOutcome.FETCH, EngineOutcome.SKIP)) {
    EngineOutcome.FETCH -> requireNotNull(decision.text) { "Missing torrent key prefix" }
    else -> null
  }
}

/** Whether the archive list on [site] needs the GP funds. */
internal fun archiveListNeedsFunds(
  site: GalleryUrlSite,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): Boolean =
  decideEngine(
      EngineDecisionRequest(kind = EngineDecisionKind.ARCHIVE_LIST, site = site),
      nativeCall,
    )
    .outcomeIn(EngineOutcome.FETCH, EngineOutcome.SKIP) == EngineOutcome.FETCH

/** Null for a valid destination [category], or the message to throw. */
internal fun favoriteCategoryError(
  category: Int,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1,
): String? {
  val decision =
    decideEngine(
      EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_CATEGORY, category = category),
      nativeCall,
    )
  return when (decision.outcomeIn(EngineOutcome.VALID, EngineOutcome.INVALID)) {
    EngineOutcome.INVALID -> requireNotNull(decision.text) { "Missing favorite category message" }
    else -> null
  }
}

/** The pause between the starts of two favorites added one by one, in milliseconds. */
internal fun favoriteAddIntervalMillis(
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeEngineDecisionV1
): Long {
  val decision =
    decideEngine(EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_PACING), nativeCall)
  require(decision.outcome == null) { "Unexpected engine decision outcome: ${decision.outcome}" }
  val millis = requireNotNull(decision.millis) { "Missing favorite pacing" }
  require(millis >= 0) { "Invalid favorite pacing" }
  return millis
}

/** V1 `eh_net::engine_decision` operation. */
private external fun nativeEngineDecisionV1(request: ByteBuffer, size: Int): ByteArray
