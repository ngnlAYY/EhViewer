package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.DarkMode

/** What the application root asks of the platform besides [DialogLabels]. */
interface RootPlatform {
  fun showToast(text: String)

  /** Tells the assistant which web page the screen shows; null when it shows none. */
  fun provideAssistUrl(url: String?)

  /** Makes [mode] the night mode of the application's windows and resources. */
  fun applyDarkMode(mode: DarkMode)

  val resumed: Flow<Boolean>
}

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
