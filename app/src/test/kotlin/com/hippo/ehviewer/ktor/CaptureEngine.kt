@file:OptIn(InternalAPI::class)

package com.hippo.ehviewer.ktor

import io.ktor.client.engine.HttpClientEngineBase
import io.ktor.client.engine.HttpClientEngineCapability
import io.ktor.client.engine.HttpClientEngineConfig
import io.ktor.client.engine.callContext
import io.ktor.client.plugins.HttpTimeoutCapability
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.Headers
import io.ktor.http.HttpProtocolVersion
import io.ktor.http.HttpStatusCode
import io.ktor.util.date.GMTDate
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.InternalAPI

/** Records each request that reaches the engine and answers it with an empty 200. */
internal class CaptureEngine : HttpClientEngineBase("capture") {
  override val config = HttpClientEngineConfig()
  override val supportedCapabilities: Set<HttpClientEngineCapability<*>> =
    setOf(HttpTimeoutCapability)
  val requests = mutableListOf<HttpRequestData>()

  override suspend fun execute(data: HttpRequestData): HttpResponseData {
    requests += data
    return HttpResponseData(
      HttpStatusCode.OK,
      GMTDate(),
      Headers.Empty,
      HttpProtocolVersion.HTTP_1_1,
      ByteReadChannel.Empty,
      callContext(),
    )
  }
}
