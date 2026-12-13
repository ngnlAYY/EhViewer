package com.ehviewer.core.network

/** WebView's cookie jar, by `Cookie` strings and `Set-Cookie` headers. */
interface CookieManager {
  /** The `Cookie` string for [url], or `null` when there is none. */
  fun getCookie(url: String): String?

  /** Stores one `Set-Cookie` [header] for [url]. */
  fun setCookie(url: String, header: String)

  suspend fun removeAllCookies()

  fun flush()
}

expect fun getCookieManager(): CookieManager
