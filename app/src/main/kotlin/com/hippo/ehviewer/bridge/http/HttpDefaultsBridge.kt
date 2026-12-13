@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** V1 operations owned by `eh_net::http_defaults`. */
@Serializable
internal enum class HttpDefaultsKind {
  @SerialName("request") REQUEST,
  @SerialName("webView") WEB_VIEW,
  @SerialName("client") CLIENT,
  @SerialName("transfer") TRANSFER,
}

/**
 * V1 request.
 *
 * @property webViewVersion The `WebView` package's `versionName`, for [HttpDefaultsKind.REQUEST]
 *   and [HttpDefaultsKind.WEB_VIEW].
 * @property desktopSite The "Desktop site" setting.
 * @property hasAccept Whether the request has an `Accept` header.
 * @property acceptLanguage The request's `Accept-Language` values, when it has the header.
 */
@Serializable
internal data class HttpDefaultsRequest(
  @EncodeDefault val version: Int = 1,
  val kind: HttpDefaultsKind,
  val webViewVersion: String? = null,
  val desktopSite: Boolean = false,
  val hasAccept: Boolean = false,
  val acceptLanguage: List<String>? = null,
)

/** How a [HeaderEdit] changes a request's headers. */
@Serializable
internal enum class HeaderOp {
  /** `appendAll(name, values)`. */
  @SerialName("append") APPEND,

  /** `remove(name)`, then `appendAll(name, values)`. */
  @SerialName("replace") REPLACE,

  /** `set(name, value)` with the one value. */
  @SerialName("set") SET,
}

/** One change to a request's headers. */
@Serializable
internal data class HeaderEdit(val op: HeaderOp, val name: String, val values: List<String>)

/** Ktor's `HttpTimeoutConfig` values; `null` is `INFINITE_TIMEOUT_MS`. */
@Serializable
internal data class Timeouts(
  val requestMillis: Long? = null,
  val connectMillis: Long? = null,
  val socketMillis: Long? = null,
)

/** V1 result; the fields the operation does not produce are empty. */
@Serializable
internal data class HttpDefaultsPlan(
  val kind: HttpDefaultsKind,
  val edits: List<HeaderEdit> = emptyList(),
  val userAgent: String? = null,
  val timeouts: Timeouts? = null,
)

/** Runs one `eh_net::http_defaults` operation and validates its envelope. */
internal fun planHttpDefaults(
  request: HttpDefaultsRequest,
  nativeCall: (ByteBuffer, Int) -> ByteArray = ::nativeHttpDefaultsV1,
): HttpDefaultsPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<HttpDefaultsPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "HTTP defaults",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "httpDefaults") {
    "Unexpected HTTP defaults contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing HTTP defaults payload" }
  require(plan.kind == request.kind) { "Invalid HTTP defaults result" }
  return plan
}

/** The `User-Agent` `WebView` sends. */
internal fun planWebViewUserAgent(
  webViewVersion: String,
  plan: (HttpDefaultsRequest) -> HttpDefaultsPlan = ::planHttpDefaults,
): String =
  checkNotNull(
    plan(HttpDefaultsRequest(kind = HttpDefaultsKind.WEB_VIEW, webViewVersion = webViewVersion))
      .userAgent
  ) {
    "Missing WebView user agent"
  }

/**
 * The client's timeouts ([HttpDefaultsKind.CLIENT]) or a transfer's ([HttpDefaultsKind.TRANSFER]).
 */
internal fun planTimeouts(
  kind: HttpDefaultsKind,
  plan: (HttpDefaultsRequest) -> HttpDefaultsPlan = ::planHttpDefaults,
): Timeouts {
  require(kind == HttpDefaultsKind.CLIENT || kind == HttpDefaultsKind.TRANSFER)
  return checkNotNull(plan(HttpDefaultsRequest(kind = kind)).timeouts) { "Missing timeouts" }
}

/** V1 `eh_net::http_defaults` operation. */
private external fun nativeHttpDefaultsV1(request: ByteBuffer, size: Int): ByteArray
