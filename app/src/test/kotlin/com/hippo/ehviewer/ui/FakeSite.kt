@file:OptIn(InternalAPI::class)

package com.hippo.ehviewer.ui

import com.hippo.ehviewer.EhApplication
import io.ktor.client.HttpClient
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
import java.io.File
import java.io.IOException
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/** The sample pages the screen tests load. */
private const val PAGES = "src/test/site"

/**
 * Puts a fake site behind the app's two HTTP clients for one test, so screens that load pages run
 * the real exchange plans and parsers without the network. [answer] gives each request's page; a
 * request it does not answer fails as an unreachable host would. Every request is kept in
 * [requests]. The clients are `by lazy` properties of `EhApplication`, so the rule swaps the value
 * each lazy holds and puts the old one back afterwards.
 */
internal class FakeSite(private val answer: (HttpRequestData) -> String?) : TestWatcher() {
  val requests = mutableListOf<HttpRequestData>()

  private val engine =
    object : HttpClientEngineBase("fake-site") {
      override val config = HttpClientEngineConfig()
      override val supportedCapabilities: Set<HttpClientEngineCapability<*>> =
        setOf(HttpTimeoutCapability)

      override suspend fun execute(data: HttpRequestData): HttpResponseData {
        requests += data
        val page = answer(data) ?: throw IOException("No page for ${data.url}")
        return HttpResponseData(
          HttpStatusCode.OK,
          GMTDate(),
          Headers.Empty,
          HttpProtocolVersion.HTTP_1_1,
          ByteReadChannel(page.toByteArray()),
          callContext(),
        )
      }
    }

  private val swapped = mutableListOf<Pair<Lazy<*>, Any?>>()

  override fun starting(description: Description) {
    swap("ktorClient", HttpClient(engine))
    swap("noRedirectKtorClient", HttpClient(engine) { followRedirects = false })
  }

  override fun finished(description: Description) {
    swapped.forEach { (lazy, old) -> valueField(lazy).set(lazy, old) }
    swapped.clear()
  }

  private fun swap(name: String, client: HttpClient) {
    val delegate =
      EhApplication::class.java.getDeclaredField("$name\$delegate").apply { isAccessible = true }
    val lazy = delegate.get(null) as Lazy<*>
    val field = valueField(lazy)
    swapped += lazy to field.get(lazy)
    field.set(lazy, client)
  }

  private fun valueField(lazy: Lazy<*>) =
    lazy.javaClass.getDeclaredField("_value").apply { isAccessible = true }

  companion object {
    /** A sample page from [PAGES]. */
    fun page(name: String) = File(PAGES, name).readText()
  }
}
