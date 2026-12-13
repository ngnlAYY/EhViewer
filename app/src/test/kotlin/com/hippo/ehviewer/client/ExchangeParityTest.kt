package com.hippo.ehviewer.client

import com.hippo.ehviewer.bridge.http.ExchangeWire
import com.hippo.ehviewer.ktor.CaptureEngine
import io.ktor.client.HttpClient
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.forms.FormDataContent
import io.ktor.client.request.request
import io.ktor.client.request.url
import io.ktor.http.HttpMethod
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking

/**
 * Sends each request of `exchange_wire.tsv` as `EhEngine` built it before C4 slice 4 and as
 * [applyExchangePlan] builds it from the Rust plan, and compares what reaches the engine: method,
 * URL, every header in order, the form and the redirect choice.
 */
class ExchangeParityTest {
  private class Legacy(val followRedirects: Boolean, val block: HttpRequestBuilder.() -> Unit)

  /** `ehRequest(url, referer, origin, builder)`, or `noRedirectEhRequest` without [follow]. */
  private fun legacy(
    url: String,
    referer: String? = null,
    origin: String? = null,
    follow: Boolean = true,
    builder: HttpRequestBuilder.() -> Unit = {},
  ) =
    Legacy(follow) {
      url(url)
      applyEhConfig(referer, origin)
      builder()
    }

  private val legacy =
    mapOf(
      "originalImage" to
        legacy(
          "https://e-hentai.org/fullimg/12/1/x/a.jpg",
          "https://e-hentai.org/s/abc/12-1",
          follow = false,
        ),
      "multiPageViewer" to legacy("https://e-hentai.org/mpv/12/abc", REFERER_E),
      "multiPageViewerEx" to legacy("https://exhentai.org/mpv/12/abc", REFERER_EX),
      "torrentList" to
        legacy(
          "https://e-hentai.org/gallerytorrents.php?gid=12&t=abc",
          "https://e-hentai.org/g/12/abc",
        ),
      "home" to legacy(URL_HOME),
      "funds" to legacy("https://e-hentai.org/exchange.php?t=gp"),
      "news" to legacy("https://e-hentai.org/news.php", REFERER_E),
      "forums" to legacy(URL_FORUMS),
      "profile" to legacy("https://forums.e-hentai.org/index.php?showuser=1", URL_FORUMS),
      "userConfig" to legacy("https://e-hentai.org/uconfig.php"),
      "userConfigEx" to legacy("https://exhentai.org/uconfig.php"),
      "galleryPage" to legacy("https://e-hentai.org/s/def/12-1", "https://e-hentai.org/g/12/abc"),
      "galleryList" to legacy("https://e-hentai.org/?f_search=a+b", REFERER_E),
      "galleryListEx" to legacy("https://exhentai.org/", REFERER_EX),
      "galleryDetail" to legacy("https://e-hentai.org/g/12/abc/", REFERER_E),
      "previews" to legacy("https://e-hentai.org/g/12/abc/?p=1", REFERER_E),
      "favorites" to legacy("https://e-hentai.org/favorites.php", REFERER_E),
      "favoriteNote" to
        legacy(
          "https://e-hentai.org/gallerypopups.php?gid=12&t=abc&act=addfav",
          "https://e-hentai.org/g/12/abc",
        ),
      "signIn" to
        legacy(
          "https://forums.e-hentai.org/index.php?act=Login&CODE=01",
          SIGN_IN_REFERER,
          "https://forums.e-hentai.org",
        ) {
          formBody {
            append("referer", SIGN_IN_REFERER)
            append("b", "")
            append("bt", "")
            append("UserName", USERNAME)
            append("PassWord", PASSWORD)
            append("CookieDate", "1")
          }
        },
      "resetImageLimits" to
        legacy(URL_HOME) { formBody { append("reset_imagelimit", "Reset Quota") } },
      "commentResult" to legacy("https://e-hentai.org/g/12/abc/", "https://e-hentai.org/g/12/abc/"),
      "commentResultMoved" to
        legacy("https://e-hentai.org/g/12/abc/?hc=1", "https://e-hentai.org/g/12/abc/"),
    )

  private data class Sent(
    val method: HttpMethod,
    val url: String,
    val headers: List<Pair<String, List<String>>>,
    val form: List<Pair<String, List<String>>>?,
    val contentType: String?,
    val followRedirects: Boolean,
  )

  private fun send(followRedirects: Boolean, block: HttpRequestBuilder.() -> Unit): Sent {
    val engine = CaptureEngine()
    HttpClient(engine).use { client -> runBlocking { client.request(block) } }
    val data = engine.requests.single()
    val form = data.body as? FormDataContent
    return Sent(
      data.method,
      data.url.toString(),
      data.headers.entries().map { it.key to it.value },
      form?.formData?.entries()?.map { it.key to it.value },
      data.body.contentType?.toString(),
      followRedirects,
    )
  }

  @Test
  fun everyPlannedRequestIsTheOneEhEngineBuilt() {
    assertEquals(ExchangeWire.requests.keys, legacy.keys)
    for ((name, old) in legacy) {
      val plan = ExchangeWire.plan(name)
      val expected = send(old.followRedirects, old.block)
      val actual = send(plan.followRedirects) { applyExchangePlan(plan, USERNAME, PASSWORD) }
      assertEquals(expected, actual, name)
    }
  }

  @Test
  fun theFormsAreSent() {
    val signIn = ExchangeWire.plan("signIn")
    val sent = send(signIn.followRedirects) { applyExchangePlan(signIn, USERNAME, PASSWORD) }
    assertEquals(HttpMethod.Post, sent.method)
    assertEquals(
      listOf(
        "referer" to listOf(SIGN_IN_REFERER),
        "b" to listOf(""),
        "bt" to listOf(""),
        "UserName" to listOf(USERNAME),
        "PassWord" to listOf(PASSWORD),
        "CookieDate" to listOf("1"),
      ),
      sent.form,
    )
    assertEquals(false, ExchangeWire.plan("originalImage").followRedirects)
  }

  private companion object {
    const val REFERER_E = "https://e-hentai.org"
    const val REFERER_EX = "https://exhentai.org"
    const val URL_HOME = "https://e-hentai.org/home.php"
    const val URL_FORUMS = "https://forums.e-hentai.org/"
    const val SIGN_IN_REFERER = "https://forums.e-hentai.org/index.php?act=Login&CODE=00"
    const val USERNAME = "user name"
    const val PASSWORD = "p@ss word&"
  }
}
