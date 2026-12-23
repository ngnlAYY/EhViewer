package moe.tarsin.ehviewer.rust.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.expressiveLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/**
 * The colors the platform gives: dynamic color on Android 12 and later, the scheme seeded by the
 * wallpaper's colors on Android 8.1 to 11, and [baselineColorScheme] elsewhere.
 */
@Composable internal expect fun platformColorScheme(dark: Boolean, amoled: Boolean): ColorScheme

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
internal fun baselineColorScheme(dark: Boolean, amoled: Boolean): ColorScheme =
  if (dark) darkColorScheme().amoled(amoled) else expressiveLightColorScheme()

internal fun ColorScheme.amoled(amoled: Boolean): ColorScheme =
  if (amoled) {
    copy(
      surface = Color.Black,
      onSurface = Color.White,
      background = Color.Black,
      onBackground = Color.White,
    )
  } else {
    this
  }

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
object EhMotionScheme : MotionScheme by MotionScheme.expressive() {
  override fun <T> defaultSpatialSpec() = defaultEffectsSpec<T>()
}
