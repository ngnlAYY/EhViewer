package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.DarkMode

/**
 * What the application root asks of the platform besides the buttons' texts: the short text outside
 * the window's content, the page the assistant sees and the activity's resumed state.
 */
interface RootPlatform {
  /** Shows [text] briefly outside the window's content. */
  fun showToast(text: String)

  /** Tells the assistant which web page the screen shows; null when it shows none. */
  fun provideAssistUrl(url: String?)

  /** Makes [mode] the night mode of the application's windows and resources. */
  fun applyDarkMode(mode: DarkMode)

  /** Whether the activity is resumed, with each change. */
  val resumed: Flow<Boolean>
}

/** The platform of the application root. */
val LocalRootPlatform =
  staticCompositionLocalOf<RootPlatform> {
    error("CompositionLocal LocalRootPlatform not present!")
  }

/** Tells the assistant that the screen shows the web page [url] while this is composed. */
@Composable
fun ProvideAssistContent(url: String) {
  val platform = LocalRootPlatform.current
  DisposableEffect(platform, url) {
    platform.provideAssistUrl(url)
    onDispose { platform.provideAssistUrl(null) }
  }
}
