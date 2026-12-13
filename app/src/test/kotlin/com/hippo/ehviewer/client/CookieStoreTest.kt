package com.hippo.ehviewer.client

import com.ehviewer.core.network.CookieManager
import com.hippo.ehviewer.bridge.auth.CookieFailure
import com.hippo.ehviewer.bridge.auth.CookieFailureKind
import com.hippo.ehviewer.bridge.auth.CookieStoreKind
import com.hippo.ehviewer.bridge.auth.CookieStorePlan
import com.hippo.ehviewer.bridge.auth.CookieStoreRequest
import com.hippo.ehviewer.bridge.auth.SiteCookies
import io.ktor.http.Url
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlinx.coroutines.runBlocking

class CookieStoreTest {
  private class FakeManager(private val stored: Map<String, String>) : CookieManager {
    val calls = mutableListOf<String>()

    override fun getCookie(url: String): String? {
      calls += "get $url"
      return stored[url]
    }

    override fun setCookie(url: String, header: String) {
      calls += "set $url $header"
    }

    override suspend fun removeAllCookies() {
      calls += "removeAll"
    }

    override fun flush() {
      calls += "flush"
    }
  }

  private val requests = mutableListOf<CookieStoreRequest>()

  private fun store(manager: CookieManager, plan: (CookieStoreRequest) -> CookieStorePlan) =
    CookieStore(manager) { request ->
      requests += request
      plan(request)
    }

  private val site =
    SiteCookies(
      signedIn = true,
      memberId = "1",
      passHash = "p",
      igneous = "i",
      hathPerks = "q",
      cloudflareBypassed = true,
    )

  @Test
  fun siteReadsPassTheStoredStringForEachSite() {
    val manager = FakeManager(mapOf("https://e-hentai.org" to "e", "https://exhentai.org" to "ex"))
    val store =
      store(manager) {
        CookieStorePlan(
          kind = it.kind,
          site = if (it.cookies == "e") site else site.copy(igneous = "x"),
        )
      }
    assertEquals(true, store.hasSignedIn())
    assertEquals("1", store.getUserId())
    assertEquals("q", store.getHathPerks())
    assertEquals(true, store.isCloudflareBypassed())
    assertEquals(
      listOf("ipb_member_id" to "1", "ipb_pass_hash" to "p", "igneous" to "x"),
      store.getIdentityCookies(),
    )
    assertEquals(
      List(5) { "get https://e-hentai.org" } + "get https://exhentai.org",
      manager.calls,
    )
    assertEquals(
      listOf("e", "e", "e", "e", "e", "ex"),
      requests.map { it.cookies },
    )
    assertEquals(setOf(CookieStoreKind.SITE), requests.map { it.kind }.toSet())
    assertFailsWith<IllegalStateException> {
      store(FakeManager(emptyMap())) { CookieStorePlan(kind = it.kind) }.hasSignedIn()
    }
  }

  @Test
  fun requestsSendThePlannedHeader() {
    val url = Url("https://e-hentai.org/g/1/abc/")
    val manager = FakeManager(mapOf(url.toString() to "a=1"))
    val store =
      store(manager) { CookieStorePlan(kind = it.kind, header = it.cookies?.let { "$it; nw=1" }) }
    assertEquals("a=1; nw=1", store.requestCookieHeader(url))
    assertEquals(
      CookieStoreRequest(kind = CookieStoreKind.REQUEST, host = "e-hentai.org", cookies = "a=1"),
      requests.single(),
    )
    assertNull(store.requestCookieHeader(Url("https://exhentai.org/")))
  }

  @Test
  fun writesHappenInOrderBeforeTheFailure() {
    val url = Url("https://e-hentai.org/home.php")
    val manager = FakeManager(emptyMap())
    val store =
      store(manager) {
        CookieStorePlan(
          kind = it.kind,
          writes = listOf("a=1; \$x-enc=RAW", "b=2; \$x-enc=RAW"),
          failure = CookieFailure(CookieFailureKind.NUMBER_FORMAT, "For input string: \"x\""),
        )
      }
    val failure =
      assertFailsWith<NumberFormatException> {
        store.saveResponseCookies(url, listOf("a=1, b=2", "c=3; Max-Age=x"))
      }
    assertEquals("For input string: \"x\"", failure.message)
    assertEquals(
      listOf("set $url a=1; \$x-enc=RAW", "set $url b=2; \$x-enc=RAW"),
      manager.calls,
    )
    assertEquals(
      CookieStoreRequest(
        kind = CookieStoreKind.RESPONSE,
        headers = listOf("a=1, b=2", "c=3; Max-Age=x"),
      ),
      requests.single(),
    )
  }

  @Test
  fun captureClearAndPlatformCallsReachTheManager() = runBlocking {
    val manager = FakeManager(emptyMap())
    val store = store(manager) { CookieStorePlan(kind = it.kind, writes = listOf(it.kind.name)) }
    store.captureRequestCookies(Url("https://exhentai.org/"), "a=1")
    store.clearIgneous()
    store.flush()
    store.removeAllCookies()
    assertEquals(
      listOf(
        "set https://exhentai.org/ CAPTURE",
        "set https://exhentai.org CLEAR_IGNEOUS",
        "flush",
        "removeAll",
      ),
      manager.calls,
    )
    assertEquals(
      listOf(
        CookieStoreRequest(kind = CookieStoreKind.CAPTURE, cookies = "a=1"),
        CookieStoreRequest(kind = CookieStoreKind.CLEAR_IGNEOUS),
      ),
      requests,
    )
  }
}
