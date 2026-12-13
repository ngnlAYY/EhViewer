package com.hippo.ehviewer.ui.login

import android.app.Application
import android.content.pm.PackageInfo
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowWebView

private const val SCREENSHOTS = "src/test/screenshots/webviewsignin"

/** The WebView version the tests' device reports. */
private const val WEB_VIEW_VERSION = "131.0.6778.135"

/** The mobile `User-Agent` `eh_net::http_defaults` plans for [WEB_VIEW_VERSION]. */
private const val MOBILE_USER_AGENT =
  "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) " +
    "Chrome/131.0.0.0 Mobile Safari/537.36"

/**
 * Screenshot gate for [WebViewSignInScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. Robolectric's `WebView`
 * draws no page, so they show where the `WebView` is once the sign-in attempt began, not the
 * sign-in page. The session runs through the host build of the Rust library, and the `WebView`
 * reports the version [WEB_VIEW_VERSION] for its `User-Agent`.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class WebViewSignInScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private fun showScreen() {
    ShadowWebView.setCurrentWebViewPackage(
      PackageInfo().apply {
        packageName = "com.google.android.webview"
        versionName = WEB_VIEW_VERSION
      }
    )
    host.show { WebViewSignInScreen(EmptyDestinationsNavigator) }
  }

  /**
   * The pixels cannot tell whether the `WebView` is shown, so this checks it: once the attempt
   * began, the sign-in page loads in a `WebView` with JavaScript and the planned `User-Agent`.
   */
  private fun assertSignInPageLoads() = composeRule.runOnIdle {
    val webView = checkNotNull(composeRule.activity.window.decorView.findWebView())
    assertEquals(EhUrl.URL_SIGN_IN, shadowOf(webView).lastLoadedUrl)
    assertTrue(webView.settings.javaScriptEnabled)
    assertEquals(MOBILE_USER_AGENT, webView.settings.userAgentString)
  }

  private fun View.findWebView(): WebView? =
    this as? WebView
      ?: (this as? ViewGroup)?.let { group ->
        (0 until group.childCount).firstNotNullOfOrNull { group.getChildAt(it).findWebView() }
      }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAttemptBegun() {
    showScreen()
    assertSignInPageLoads()
    host.capture("compact_attempt_begun")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedAttemptBegun() {
    showScreen()
    assertSignInPageLoads()
    host.capture("expanded_attempt_begun")
  }
}
