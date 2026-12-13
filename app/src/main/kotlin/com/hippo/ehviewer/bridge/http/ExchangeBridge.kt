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

/** V1 operations owned by `eh_net::exchange`, one per `EhEngine` request. */
@Serializable
internal enum class ExchangeKind {
  @SerialName("originalImage") ORIGINAL_IMAGE,
  @SerialName("multiPageViewer") MULTI_PAGE_VIEWER,
  @SerialName("torrentList") TORRENT_LIST,
  @SerialName("home") HOME,
  @SerialName("funds") FUNDS,
  @SerialName("news") NEWS,
  @SerialName("forums") FORUMS,
  @SerialName("profile") PROFILE,
  @SerialName("userConfig") USER_CONFIG,
  @SerialName("galleryPage") GALLERY_PAGE,
  @SerialName("galleryList") GALLERY_LIST,
  @SerialName("galleryDetail") GALLERY_DETAIL,
  @SerialName("previews") PREVIEWS,
  @SerialName("favorites") FAVORITES,
  @SerialName("favoriteNote") FAVORITE_NOTE,
  @SerialName("signIn") SIGN_IN,
  @SerialName("resetImageLimits") RESET_IMAGE_LIMITS,
  @SerialName("commentResult") COMMENT_RESULT,
}

/**
 * V1 request.
 *
 * @property site The gallery site setting.
 * @property url The target of the kinds that read a given URL; for [ExchangeKind.COMMENT_RESULT],
 *   the gallery URL the comment was posted to.
 * @property referer [ExchangeKind.ORIGINAL_IMAGE]: the caller's `Referer`.
 * @property location [ExchangeKind.COMMENT_RESULT]: the comment response's `Location`.
 */
@Serializable
internal data class ExchangeRequest(
  @EncodeDefault val version: Int = 1,
  val kind: ExchangeKind,
  val site: GalleryUrlSite,
  val url: String? = null,
  val referer: String? = null,
  val location: String? = null,
  val gid: Long = 0,
  val token: String = "",
)

@Serializable
internal enum class ExchangeMethod {
  @SerialName("get") GET,
  @SerialName("post") POST,
}

/** A form value Android supplies. */
@Serializable
internal enum class ExchangeCredential {
  @SerialName("username") USERNAME,
  @SerialName("password") PASSWORD,
}

/** One form field; Android puts the [credential] in place of an empty [value]. */
@Serializable
internal data class ExchangeField(
  val name: String,
  val value: String,
  val credential: ExchangeCredential? = null,
)

/** V1 result: one request to send, [attempts] times at most while it fails. */
@Serializable
internal data class ExchangePlan(
  val kind: ExchangeKind,
  val method: ExchangeMethod,
  val url: String,
  val referer: String? = null,
  val origin: String? = null,
  val form: List<ExchangeField> = emptyList(),
  val followRedirects: Boolean,
  val attempts: Int,
)

/** Plans one `EhEngine` exchange and validates its envelope. */
internal fun planExchange(
  request: ExchangeRequest,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeExchangeV1,
): ExchangePlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<ExchangePlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "Exchange",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "exchange") {
    "Unexpected exchange contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing exchange payload" }
  require(plan.kind == request.kind && plan.attempts >= 1) { "Invalid exchange result" }
  return plan
}

/** The field's value, with the sign-in credentials in the fields marked for them. */
internal fun ExchangeField.value(username: String?, password: String?): String =
  when (credential) {
    null -> value
    ExchangeCredential.USERNAME -> requireNotNull(username) { "Missing user name" }
    ExchangeCredential.PASSWORD -> requireNotNull(password) { "Missing password" }
  }

/** V1 `eh_net::exchange` operation. */
private external fun nativeExchangeV1(request: ByteBuffer, size: Int): ByteArray
