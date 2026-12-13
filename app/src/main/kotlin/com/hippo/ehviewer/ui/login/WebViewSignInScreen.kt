package com.hippo.ehviewer.ui.login

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import com.ehviewer.core.util.logcat
import com.google.accompanist.web.WebView
import com.google.accompanist.web.rememberWebViewState
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhCookieStore
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.util.setDefaultSettings
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator

/**
 * Signs in through the site's own page. Rust owns the screen's state
 * (`eh_domain::screen::web_view_sign_in`); this function reports the page's loading state with the
 * cookie store's facts and runs the session steps Rust asks for.
 */
@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.WebViewSignInScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val state = rememberWebViewState(url = EhUrl.URL_SIGN_IN)
    val model = rememberWebViewSignInScreenModel()
    val session = LocalWebViewSignInSession.current
    LaunchedEffect(state) {
      WebViewSignInController(
          model = model,
          session = session,
          pages = snapshotFlow { !state.isLoading },
          cookies = {
            PageCookies(EhCookieStore.isCloudflareBypassed(), EhCookieStore.hasSignedIn())
          },
          flushCookies = EhCookieStore::flush,
          disableDesktopSite = { Settings.desktopSite.value = false },
          destroyWebView = { state.webView?.destroy() },
          popBack = { navigator.popBackStack() },
          logFailure = { error ->
            logcat("WebViewSignIn") { "Session handoff failed: ${error::class.simpleName}" }
          },
        )
        .launched()
    }
    if (model.view.showWebView) {
      WebView(
        state = state,
        modifier = Modifier.fillMaxSize(),
        onCreated = { it.setDefaultSettings() },
      )
    }
  }
