package com.ehviewer.core.network

import kotlin.coroutines.resume
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

class AndroidCookieManager : CookieManager {
  private val manager = android.webkit.CookieManager.getInstance()

  override fun getCookie(url: String): String? = manager.getCookie(url)

  override fun setCookie(url: String, header: String) = manager.setCookie(url, header)

  override suspend fun removeAllCookies() =
    withContext(NonCancellable) {
      withContext(Dispatchers.Main.immediate) {
        suspendCancellableCoroutine { continuation ->
          manager.removeAllCookies {
            if (continuation.isActive) continuation.resume(Unit)
          }
        }
      }
      withContext(Dispatchers.IO) { manager.flush() }
    }

  override fun flush() = manager.flush()
}

actual fun getCookieManager(): CookieManager = AndroidCookieManager()
