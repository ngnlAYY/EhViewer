@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.auth

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import io.ktor.http.URLDecodeException
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** V1 operations owned by `eh_net::cookie::store`. */
@Serializable
internal enum class CookieStoreKind {
  @SerialName("request") REQUEST,
  @SerialName("response") RESPONSE,
  @SerialName("capture") CAPTURE,
  @SerialName("site") SITE,
  @SerialName("clearIgneous") CLEAR_IGNEOUS,
}

/**
 * V1 request.
 *
 * @property host The request URL's host, for [CookieStoreKind.REQUEST].
 * @property cookies A `CookieManager` string (`null` when it has none for the URL) or, for
 *   [CookieStoreKind.CAPTURE], the request's own `Cookie` header.
 * @property headers A response's `Set-Cookie` headers, for [CookieStoreKind.RESPONSE].
 */
@Serializable
internal data class CookieStoreRequest(
  @EncodeDefault val version: Int = 1,
  val kind: CookieStoreKind,
  val host: String? = null,
  val cookies: String? = null,
  val headers: List<String>? = null,
)

/** The JVM exception class Ktor throws. */
@Serializable
internal enum class CookieFailureKind {
  @SerialName("illegalArgument") ILLEGAL_ARGUMENT,
  @SerialName("noSuchElement") NO_SUCH_ELEMENT,
  @SerialName("numberFormat") NUMBER_FORMAT,
  @SerialName("urlDecode") URL_DECODE,
}

/** An exception Ktor throws, by class and message. */
@Serializable
internal data class CookieFailure(val kind: CookieFailureKind, val message: String) {
  /** The exception Ktor's cookie codec throws in this case. */
  fun toException(): Exception =
    when (kind) {
      CookieFailureKind.ILLEGAL_ARGUMENT -> IllegalArgumentException(message)
      CookieFailureKind.NO_SUCH_ELEMENT -> NoSuchElementException(message)
      CookieFailureKind.NUMBER_FORMAT -> NumberFormatException(message)
      CookieFailureKind.URL_DECODE -> URLDecodeException(message)
    }
}

/** What `EhCookieStore` reads from one site's `CookieManager` string. */
@Serializable
internal data class SiteCookies(
  val signedIn: Boolean,
  val memberId: String? = null,
  val passHash: String? = null,
  val igneous: String? = null,
  val hathPerks: String? = null,
  val cloudflareBypassed: Boolean,
)

/**
 * V1 result; the fields the operation does not produce are empty.
 *
 * @property header For [CookieStoreKind.REQUEST]: the `Cookie` header, or `null` to remove it.
 * @property writes The `CookieManager.setCookie` headers, in order.
 * @property failure The exception to throw after [writes].
 */
@Serializable
internal data class CookieStorePlan(
  val kind: CookieStoreKind,
  val header: String? = null,
  val writes: List<String> = emptyList(),
  val failure: CookieFailure? = null,
  val site: SiteCookies? = null,
)

/** Runs one `eh_net::cookie::store` operation and validates its envelope. */
internal fun planCookieStore(
  request: CookieStoreRequest,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeCookieStoreV1,
): CookieStorePlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<CookieStorePlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "Cookie store",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "cookieStore") {
    "Unexpected cookie store contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing cookie store payload" }
  require(plan.kind == request.kind) { "Invalid cookie store result" }
  return plan
}

/** V1 `eh_net::cookie::store` operation. */
private external fun nativeCookieStoreV1(request: ByteBuffer, size: Int): ByteArray
