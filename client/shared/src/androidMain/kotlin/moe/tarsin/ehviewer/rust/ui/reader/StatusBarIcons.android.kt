package moe.tarsin.ehviewer.rust.ui.reader

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.res.Configuration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat

@Composable
internal actual fun StatusBarIcons(dark: Boolean) {
  val view = LocalView.current
  // Edge to edge sets the theme's icons again at every configuration change the activity handles.
  val configuration = LocalConfiguration.current
  DisposableEffect(view, dark, configuration) {
    val window = view.context.activity()?.window
    val controller = window?.let { WindowCompat.getInsetsController(it, view) }
    controller?.isAppearanceLightStatusBars = dark
    // The theme may have changed since this entered, so the icons go back to what it asks now.
    onDispose {
      val night = view.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
      controller?.isAppearanceLightStatusBars = night != Configuration.UI_MODE_NIGHT_YES
    }
  }
}

/** The activity [this] is or wraps, or null when there is none. */
fun Context.activity(): Activity? =
  when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
  }
