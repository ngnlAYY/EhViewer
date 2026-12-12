/*
 * Copyright 2021 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *      https://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

package com.google.accompanist.web

import android.graphics.Bitmap
import android.view.ViewGroup.LayoutParams
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.google.accompanist.web.LoadingState.Finished
import com.google.accompanist.web.LoadingState.Loading
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * A wrapper around the Android View WebView to provide a basic WebView composable.
 *
 * The WebView attempts to set the layoutParams based on the Compose modifier passed in. Back
 * presses navigate the WebView back while it has history.
 *
 * @param state The webview state holder where the Uri to load is defined.
 * @param modifier A compose modifier
 * @param navigator An optional navigator object that can be used to control the WebView's
 *   navigation from outside the composable.
 * @param onCreated Called when the WebView is first created, this can be used to set additional
 *   settings on the WebView. WebChromeClient and WebViewClient should not be set here as they will
 *   be subsequently overwritten after this lambda is called.
 */
@Composable
fun WebView(
  state: WebViewState,
  modifier: Modifier = Modifier,
  navigator: WebViewNavigator = rememberWebViewNavigator(),
  onCreated: (WebView) -> Unit = {},
) {
  BoxWithConstraints(modifier) {
    // WebView changes it's layout strategy based on
    // it's layoutParams. We convert from Compose Modifier to
    // layout params here.
    val width =
      if (constraints.hasFixedWidth) {
        LayoutParams.MATCH_PARENT
      } else {
        LayoutParams.WRAP_CONTENT
      }
    val height =
      if (constraints.hasFixedHeight) {
        LayoutParams.MATCH_PARENT
      } else {
        LayoutParams.WRAP_CONTENT
      }

    WebView(
      state,
      FrameLayout.LayoutParams(width, height),
      navigator,
      onCreated,
    )
  }
}

@Composable
private fun WebView(
  state: WebViewState,
  layoutParams: FrameLayout.LayoutParams,
  navigator: WebViewNavigator,
  onCreated: (WebView) -> Unit,
) {
  val webView = state.webView

  BackHandler(navigator.canGoBack) {
    webView?.goBack()
  }

  webView?.let { wv ->
    LaunchedEffect(wv, navigator) {
      with(navigator) {
        wv.handleNavigationEvents()
      }
    }

    LaunchedEffect(wv, state) {
      snapshotFlow { state.url }
        .collect { url ->
          wv.loadUrl(url)
        }
    }
  }

  // Set the state of the client and chrome client
  // This is done internally to ensure they always are the same instance as the
  // parent Web composable
  val client = remember { AccompanistWebViewClient() }
  val chromeClient = remember { AccompanistWebChromeClient() }
  client.state = state
  client.navigator = navigator
  chromeClient.state = state

  AndroidView(
    factory = { context ->
      WebView(context)
        .apply {
          onCreated(this)

          this.layoutParams = layoutParams

          webChromeClient = chromeClient
          webViewClient = client
        }
        .also { state.webView = it }
    }
  )
}

private class AccompanistWebViewClient : WebViewClient() {
  lateinit var state: WebViewState
  lateinit var navigator: WebViewNavigator

  override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
    super.onPageStarted(view, url, favicon)
    state.loadingState = Loading(0.0f)
  }

  override fun onPageFinished(view: WebView, url: String?) {
    super.onPageFinished(view, url)
    state.loadingState = Finished
  }

  override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
    super.doUpdateVisitedHistory(view, url, isReload)

    navigator.canGoBack = view.canGoBack()
  }
}

private class AccompanistWebChromeClient : WebChromeClient() {
  lateinit var state: WebViewState

  override fun onProgressChanged(view: WebView, newProgress: Int) {
    super.onProgressChanged(view, newProgress)
    if (state.loadingState is Finished) return
    state.loadingState = Loading(newProgress / 100.0f)
  }
}

/** Sealed class for constraining possible loading states. See [Loading] and [Finished]. */
sealed class LoadingState {
  /** Describes a WebView that has not yet loaded for the first time. */
  data object Initializing : LoadingState()

  /**
   * Describes a webview between `onPageStarted` and `onPageFinished` events, contains a [progress]
   * property which is updated by the webview.
   */
  data class Loading(val progress: Float) : LoadingState()

  /** Describes a webview that has finished loading content. */
  data object Finished : LoadingState()
}

/**
 * A state holder to hold the state for the WebView. In most cases this will be remembered using the
 * rememberWebViewState(uri) function.
 */
@Stable
class WebViewState(url: String) {
  /** The url being loaded by the WebView */
  var url: String by mutableStateOf(url)

  /**
   * Whether the WebView is currently [LoadingState.Loading] data in its main frame (along with
   * progress) or the data loading has [LoadingState.Finished]. See [LoadingState]
   */
  var loadingState: LoadingState by mutableStateOf(LoadingState.Initializing)
    internal set

  /** Whether the webview is currently loading data in its main frame */
  val isLoading: Boolean
    get() = loadingState !is Finished

  internal var webView by mutableStateOf<WebView?>(null)
}

/**
 * Allows control over the navigation of a WebView from outside the composable.
 *
 * @see [rememberWebViewNavigator]
 */
@Stable
class WebViewNavigator(private val coroutineScope: CoroutineScope) {
  private val urlsToLoad: MutableSharedFlow<String> = MutableSharedFlow(replay = 1)

  // Use Dispatchers.Main to ensure that the webview methods are called on UI thread
  internal suspend fun WebView.handleNavigationEvents(): Nothing =
    withContext(Dispatchers.Main) {
      urlsToLoad.collect { url -> loadUrl(url) }
    }

  /** True when the web view is able to navigate backwards, false otherwise. */
  var canGoBack: Boolean by mutableStateOf(false)
    internal set

  fun loadUrl(url: String) {
    coroutineScope.launch { urlsToLoad.emit(url) }
  }
}

/**
 * Creates and remembers a [WebViewNavigator] using the default [CoroutineScope] or a provided
 * override.
 */
@Composable
fun rememberWebViewNavigator(
  coroutineScope: CoroutineScope = rememberCoroutineScope()
): WebViewNavigator = remember(coroutineScope) { WebViewNavigator(coroutineScope) }

/**
 * Creates a WebView state that is remembered across Compositions.
 *
 * @param url The url to load in the WebView
 */
@Composable
fun rememberWebViewState(
  url: String
): WebViewState = // Rather than using .apply {} here we will recreate the state, this prevents
// a recomposition loop when the webview updates the url itself.
remember {
  WebViewState(url)
}
  .apply { this.url = url }
