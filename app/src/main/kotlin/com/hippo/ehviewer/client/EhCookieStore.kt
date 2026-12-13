package com.hippo.ehviewer.client

import com.ehviewer.core.network.CookieManager
import com.ehviewer.core.network.getCookieManager
import com.hippo.ehviewer.bridge.auth.CookieStoreKind
import com.hippo.ehviewer.bridge.auth.CookieStorePlan
import com.hippo.ehviewer.bridge.auth.CookieStoreRequest
import com.hippo.ehviewer.bridge.auth.SiteCookies
import com.hippo.ehviewer.bridge.auth.planCookieStore
import io.ktor.http.URLBuilder
import io.ktor.http.URLProtocol
import io.ktor.http.Url

/** The application's cookies, in WebView's `CookieManager`. */
internal object EhCookieStore : CookieStore(getCookieManager())

/**
 * `eh_net::cookie::store` decides what is read and written; this runs the [CookieManager] calls.
 */
internal open class CookieStore(
  private val manager: CookieManager,
  private val plan: (CookieStoreRequest) -> CookieStorePlan = ::planCookieStore,
) {
  private val urlE = URLBuilder(URLProtocol.HTTPS, "e-hentai.org").build()
  private val urlEx = URLBuilder(URLProtocol.HTTPS, "exhentai.org").build()

  /** Removes every WebView cookie and returns only after the platform callback completes. */
  suspend fun removeAllCookies() = manager.removeAllCookies()

  fun hasSignedIn(): Boolean = site(urlE).signedIn

  fun clearIgneous() = write(urlEx, plan(CookieStoreRequest(kind = CookieStoreKind.CLEAR_IGNEOUS)))

  fun getUserId() = site(urlE).memberId

  fun getHathPerks() = site(urlE).hathPerks

  fun getIdentityCookies(): List<Pair<String, String?>> {
    val eCookies = site(urlE)
    val exCookies = site(urlEx)
    return listOf(
      KEY_IPB_MEMBER_ID to eCookies.memberId,
      KEY_IPB_PASS_HASH to eCookies.passHash,
      KEY_IGNEOUS to exCookies.igneous,
    )
  }

  fun isCloudflareBypassed() = site(urlE).cloudflareBypassed

  fun flush() = manager.flush()

  /** `HttpCookies.captureHeaderCookies`: stores the `Cookie` [header] a request already carries. */
  fun captureRequestCookies(url: Url, header: String) =
    write(url, plan(CookieStoreRequest(kind = CookieStoreKind.CAPTURE, cookies = header)))

  /** `HttpCookies.sendCookiesWith`: the `Cookie` header for [url], or `null` to remove it. */
  fun requestCookieHeader(url: Url): String? =
    plan(
        CookieStoreRequest(
          kind = CookieStoreKind.REQUEST,
          host = url.host,
          cookies = manager.getCookie(url.toString()),
        )
      )
      .header

  /** `HttpCookies.saveCookiesFrom`: stores a response's `Set-Cookie` headers for [url]. */
  fun saveResponseCookies(url: Url, setCookie: List<String>) =
    write(url, plan(CookieStoreRequest(kind = CookieStoreKind.RESPONSE, headers = setCookie)))

  private fun site(url: Url): SiteCookies =
    checkNotNull(
      plan(
          CookieStoreRequest(
            kind = CookieStoreKind.SITE,
            cookies = manager.getCookie(url.toString()),
          )
        )
        .site
    ) {
      "Missing cookie store site"
    }

  /** Sets each header for [url] in order, then throws the failure Ktor would have thrown. */
  private fun write(url: Url, plan: CookieStorePlan) {
    val target = url.toString()
    plan.writes.forEach { manager.setCookie(target, it) }
    plan.failure?.let { throw it.toException() }
  }

  private companion object {
    const val KEY_IPB_MEMBER_ID = "ipb_member_id"
    const val KEY_IPB_PASS_HASH = "ipb_pass_hash"
    const val KEY_IGNEOUS = "igneous"
  }
}
