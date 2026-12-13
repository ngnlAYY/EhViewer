package com.hippo.ehviewer.ktor

import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.http.HeaderEdit
import com.hippo.ehviewer.bridge.http.HeaderOp
import com.hippo.ehviewer.bridge.http.HttpDefaultsKind
import com.hippo.ehviewer.bridge.http.HttpDefaultsPlan
import com.hippo.ehviewer.bridge.http.HttpDefaultsRequest
import com.hippo.ehviewer.bridge.http.Timeouts
import com.hippo.ehviewer.bridge.http.planHttpDefaults
import io.ktor.client.HttpClient
import io.ktor.client.plugins.HttpClientPlugin
import io.ktor.client.plugins.HttpTimeoutConfig
import io.ktor.client.request.HttpRequestPipeline
import io.ktor.http.HeadersBuilder
import io.ktor.http.HttpHeaders
import io.ktor.util.AttributeKey

/**
 * Applies the header edits `eh_net::http_defaults` plans for each request (`Accept`,
 * `Accept-Language` and `User-Agent`), in the request pipeline's `Before` phase, where
 * `DefaultRequest` ran.
 */
internal class EhRequestDefaults private constructor(private val config: Config) {
  /** Where the plan's inputs come from. */
  class Config {
    /** The `WebView` package's `versionName`. */
    var webViewVersion: () -> String = { WebViewVersion }

    /** The "Desktop site" setting. */
    var desktopSite: () -> Boolean = { Settings.desktopSite.value }

    internal var plan: (HttpDefaultsRequest) -> HttpDefaultsPlan = ::planHttpDefaults
  }

  fun applyTo(headers: HeadersBuilder) {
    val plan =
      config.plan(
        HttpDefaultsRequest(
          kind = HttpDefaultsKind.REQUEST,
          webViewVersion = config.webViewVersion(),
          desktopSite = config.desktopSite(),
          hasAccept = HttpHeaders.Accept in headers,
          acceptLanguage = headers.getAll(HttpHeaders.AcceptLanguage),
        )
      )
    plan.edits.forEach { it.applyTo(headers) }
  }

  companion object Plugin : HttpClientPlugin<Config, EhRequestDefaults> {
    override val key = AttributeKey<EhRequestDefaults>("EhRequestDefaults")

    override fun prepare(block: Config.() -> Unit) = EhRequestDefaults(Config().apply(block))

    override fun install(plugin: EhRequestDefaults, scope: HttpClient) {
      scope.requestPipeline.intercept(HttpRequestPipeline.Before) {
        plugin.applyTo(context.headers)
      }
    }
  }
}

internal fun HeaderEdit.applyTo(headers: HeadersBuilder) {
  when (op) {
    HeaderOp.APPEND -> headers.appendAll(name, values)
    HeaderOp.REPLACE -> {
      headers.remove(name)
      headers.appendAll(name, values)
    }
    HeaderOp.SET -> headers[name] = values.single()
  }
}

/** Sets the planned [timeouts]; a missing one is Ktor's infinite timeout. */
internal fun HttpTimeoutConfig.applyTimeouts(timeouts: Timeouts) = apply {
  requestTimeoutMillis = timeouts.requestMillis ?: HttpTimeoutConfig.INFINITE_TIMEOUT_MS
  connectTimeoutMillis = timeouts.connectMillis ?: HttpTimeoutConfig.INFINITE_TIMEOUT_MS
  socketTimeoutMillis = timeouts.socketMillis ?: HttpTimeoutConfig.INFINITE_TIMEOUT_MS
}
