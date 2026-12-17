package moe.tarsin.ehviewer.rust.ui.reader

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat

@Composable
internal actual fun StatusBarIcons(dark: Boolean) {
  val view = LocalView.current
  DisposableEffect(view, dark) {
    val window = view.context.activity()?.window
    val controller = window?.let { WindowCompat.getInsetsController(it, view) }
    val previous = controller?.isAppearanceLightStatusBars
    controller?.isAppearanceLightStatusBars = dark
    onDispose { previous?.let { controller.isAppearanceLightStatusBars = it } }
  }
}

/** The activity [this] is or wraps, or null when there is none. */
fun Context.activity(): Activity? =
  when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
  }
