@file:OptIn(InternalAPI::class)

package com.hippo.ehviewer.ktor

import com.hippo.ehviewer.bridge.http.HttpDefaultsBridgeTest.Companion.DESKTOP
import com.hippo.ehviewer.bridge.http.HttpDefaultsBridgeTest.Companion.MOBILE
import com.hippo.ehviewer.bridge.http.HttpDefaultsKind
import com.hippo.ehviewer.bridge.http.HttpDefaultsWire
import com.hippo.ehviewer.bridge.http.planTimeouts
import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig
import io.ktor.client.engine.HttpClientEngineBase
import io.ktor.client.engine.HttpClientEngineCapability
import io.ktor.client.engine.HttpClientEngineConfig
import io.ktor.client.engine.callContext
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.HttpTimeoutCapability
import io.ktor.client.plugins.HttpTimeoutConfig
import io.ktor.client.plugins.api.createClientPlugin
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.plugins.timeout
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.client.request.forms.FormDataContent
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpProtocolVersion
import io.ktor.http.HttpStatusCode
import io.ktor.http.parametersOf
import io.ktor.http.userAgent
import io.ktor.util.appendIfNameAbsent
import io.ktor.util.date.GMTDate
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.InternalAPI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking

/**
 * Sends the same requests through the plugins `ktor/Common.kt` installed before C4 slice 3 and
 * through [EhRequestDefaults] with the Rust plans of `http_defaults_wire.tsv`, and compares what
 * reaches the engine: every header in order and the timeouts.
 */
class RequestDefaultsParityTest {
  private class CaptureEngine : HttpClientEngineBase("capture") {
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

  /** What `configureCommon` installed before C4 slice 3, apart from the cookie plugin. */
  private fun HttpClientConfig<*>.legacy(desktopSite: Boolean) {
    val webViewVersion = WEB_VIEW.substringBefore('.')
    val mobile =
      "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$webViewVersion.0.0.0 Mobile Safari/537.36"
    val desktop =
      "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$webViewVersion.0.0.0 Safari/537.36"
    install(HttpTimeout) {
      legacyReset()
      requestTimeoutMillis = 10_000
    }
    install(
      createClientPlugin("UserAgent") {
        onRequest { request, _ -> request.userAgent(if (desktopSite) desktop else mobile) }
      }
    )
    defaultRequest {
      headers.appendIfNameAbsent(HttpHeaders.Accept, LEGACY_ACCEPT)
      header(HttpHeaders.AcceptLanguage, LEGACY_ACCEPT_LANGUAGE)
    }
  }

  private fun HttpTimeoutConfig.legacyReset() = apply {
    requestTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
    connectTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
    socketTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
  }

  private fun HttpClientConfig<*>.current(desktop: Boolean) {
    install(HttpTimeout) {
      applyTimeouts(planTimeouts(HttpDefaultsKind.CLIENT, HttpDefaultsWire.plan))
    }
    install(EhRequestDefaults) {
      webViewVersion = { WEB_VIEW }
      desktopSite = { desktop }
      plan = HttpDefaultsWire.plan
    }
  }

  private data class Sent(
    val method: HttpMethod,
    val headers: List<Pair<String, List<String>>>,
    val timeouts: Triple<Long?, Long?, Long?>?,
  )

  private fun send(
    desktopSite: Boolean,
    configure: HttpClientConfig<*>.(Boolean) -> Unit,
    block: HttpRequestBuilder.() -> Unit,
  ): Sent {
    val engine = CaptureEngine()
    HttpClient(engine) { configure(desktopSite) }
      .use { client -> runBlocking { client.request("https://e-hentai.org/", block) } }
    val data = engine.requests.single()
    val timeout = data.getCapabilityOrNull(HttpTimeoutCapability)
    return Sent(
      data.method,
      data.headers.entries().map { it.key to it.value },
      timeout?.let {
        Triple(it.requestTimeoutMillis, it.connectTimeoutMillis, it.socketTimeoutMillis)
      },
    )
  }

  private fun assertSame(desktopSite: Boolean = false, block: HttpRequestBuilder.() -> Unit): Sent {
    val legacy = send(desktopSite, { legacy(it) }, block)
    assertEquals(legacy, send(desktopSite, { current(it) }, block))
    return legacy
  }

  private val referer: HttpRequestBuilder.() -> Unit = {
    header("Referer", "https://e-hentai.org/")
    header("Origin", "https://e-hentai.org")
  }

  @Test
  fun aPlainRequestGetsTheSameHeadersInTheSameOrder() {
    val sent = assertSame(block = referer)
    assertEquals(
      listOf("Referer", "Origin", "Accept", "Accept-Language", "User-Agent"),
      sent.headers.map { it.first }.filter { it != HttpHeaders.AcceptCharset },
    )
    assertEquals(listOf(MOBILE), sent.headers.toMap()["User-Agent"])
    assertEquals(Triple(10_000L, INFINITE, INFINITE), sent.timeouts)
  }

  @Test
  fun theDesktopSiteSettingPicksTheDesktopUserAgent() {
    val sent = assertSame(desktopSite = true, block = referer)
    assertEquals(listOf(DESKTOP), sent.headers.toMap()["User-Agent"])
  }

  @Test
  fun aRequestsOwnHeadersWinAsTheyDidInDefaultRequest() {
    assertSame { header(HttpHeaders.Accept, "application/json") }
    assertSame { headers.appendAll(HttpHeaders.Accept, emptyList()) }
    val language = assertSame {
      header(HttpHeaders.AcceptLanguage, "fr-FR")
      header("Referer", "https://e-hentai.org/")
    }
    assertEquals(
      listOf("Referer", "Accept", "Accept-Language", "User-Agent"),
      language.headers.map { it.first }.filter { it != HttpHeaders.AcceptCharset },
    )
    assertEquals(
      listOf("fr-FR", LEGACY_ACCEPT_LANGUAGE),
      language.headers.toMap()["Accept-Language"],
    )
    assertSame { header(HttpHeaders.AcceptLanguage, LEGACY_ACCEPT_LANGUAGE) }
    assertSame { headers.appendAll(HttpHeaders.AcceptLanguage, emptyList()) }
    val agent = assertSame {
      header(HttpHeaders.UserAgent, "custom")
      header("Referer", "https://e-hentai.org/")
    }
    assertEquals(HttpHeaders.UserAgent to listOf(MOBILE), agent.headers.first())
  }

  @Test
  fun formPostsAndTransfersMatch() {
    assertSame {
      method = HttpMethod.Post
      setBody(FormDataContent(parametersOf("a", "b")))
      referer()
    }
    val transfer = HttpDefaultsWire.plan.let { planTimeouts(HttpDefaultsKind.TRANSFER, it) }
    val legacy = send(false, { legacy(it) }) { timeout { legacyReset() } }
    val current = send(false, { current(it) }) { timeout { applyTimeouts(transfer) } }
    assertEquals(legacy, current)
    assertEquals(Triple(INFINITE, INFINITE, INFINITE), current.timeouts)
  }

  private companion object {
    const val WEB_VIEW = "131.0.6778.135"
    const val INFINITE = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
    const val LEGACY_ACCEPT =
      "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7"
    const val LEGACY_ACCEPT_LANGUAGE = "en-US,en;q=0.9"
  }
}
