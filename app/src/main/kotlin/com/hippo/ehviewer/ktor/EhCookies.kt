package com.hippo.ehviewer.ktor

import com.hippo.ehviewer.client.EhCookieStore
import io.ktor.client.HttpClient
import io.ktor.client.plugins.HttpClientPlugin
import io.ktor.client.request.HttpRequestPipeline
import io.ktor.client.request.HttpSendPipeline
import io.ktor.client.statement.HttpReceivePipeline
import io.ktor.client.statement.request
import io.ktor.http.HttpHeaders
import io.ktor.http.clone
import io.ktor.util.AttributeKey

/**
 * Ktor's `HttpCookies` over [EhCookieStore], in the same pipeline phases: a request's own `Cookie`
 * header is stored, the stored cookies replace it before sending, and each response's `Set-Cookie`
 * headers are stored.
 */
internal object EhCookies : HttpClientPlugin<Unit, EhCookies> {
  override val key = AttributeKey<EhCookies>("EhCookies")

  override fun prepare(block: Unit.() -> Unit) = this

  override fun install(plugin: EhCookies, scope: HttpClient) {
    scope.requestPipeline.intercept(HttpRequestPipeline.State) {
      context.headers[HttpHeaders.Cookie]?.let {
        EhCookieStore.captureRequestCookies(context.url.clone().build(), it)
      }
    }
    scope.sendPipeline.intercept(HttpSendPipeline.State) {
      val header = EhCookieStore.requestCookieHeader(context.url.clone().build())
      if (header != null) {
        context.headers[HttpHeaders.Cookie] = header
      } else {
        context.headers.remove(HttpHeaders.Cookie)
      }
    }
    scope.receivePipeline.intercept(HttpReceivePipeline.State) { response ->
      EhCookieStore.saveResponseCookies(
        response.request.url,
        response.headers.getAll(HttpHeaders.SetCookie).orEmpty(),
      )
    }
  }
}
