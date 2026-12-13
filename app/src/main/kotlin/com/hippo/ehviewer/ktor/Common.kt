package com.hippo.ehviewer.ktor

import androidx.webkit.WebViewCompat
import com.hippo.ehviewer.bridge.http.HttpDefaultsKind
import com.hippo.ehviewer.bridge.http.planTimeouts
import com.hippo.ehviewer.bridge.http.planWebViewUserAgent
import io.ktor.client.HttpClientConfig
import io.ktor.client.engine.HttpClientEngineConfig
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.timeout
import io.ktor.client.request.HttpRequestBuilder
import splitties.init.appCtx

// It's safe to assume the WebView package will always be present as we require CookieManager anyway
internal val WebViewVersion = WebViewCompat.getCurrentWebViewPackage(appCtx)!!.versionName!!

/** The `User-Agent` WebView sends, as `eh_net::http_defaults` plans it. */
val webViewUserAgent by lazy { planWebViewUserAgent(WebViewVersion) }

private val transferTimeouts by lazy { planTimeouts(HttpDefaultsKind.TRANSFER) }

/** Gives a speed-tracked transfer its planned timeouts in place of the client's. */
fun HttpRequestBuilder.transferTimeout() = timeout { applyTimeouts(transferTimeouts) }

fun <T : HttpClientEngineConfig> HttpClientConfig<T>.configureCommon(redirect: Boolean = true) =
  apply {
    install(EhCookies)
    install(HttpTimeout) { applyTimeouts(planTimeouts(HttpDefaultsKind.CLIENT)) }
    install(EhRequestDefaults)
    followRedirects = redirect
  }
