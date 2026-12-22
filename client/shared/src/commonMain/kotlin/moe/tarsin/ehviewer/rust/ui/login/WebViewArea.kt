package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import uniffi.ehviewer.PageArea

/** Whether the application lock covers the window; the host of the screens provides it. */
val LocalApplicationLocked = compositionLocalOf { false }

/**
 * The place the platform's WebView fills: [onArea] receives its rectangle in window pixels when it
 * is laid out and whenever it moves or resizes, and an empty rectangle while the WebView is to stay
 * out of sight.
 */
@Composable expect fun WebViewArea(onArea: (PageArea) -> Unit, modifier: Modifier)
