package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable

/**
 * The application's Material 3 theme. [dynamicScheme] is the platform's own scheme (dynamic color
 * on Android 12 and later); without one the theme uses the baseline dark scheme in dark mode and the
 * baseline light scheme otherwise.
 */
@Composable
fun EhTheme(
  darkTheme: Boolean = isSystemInDarkTheme(),
  dynamicScheme: ColorScheme? = null,
  content: @Composable () -> Unit,
) {
  val colors =
    dynamicScheme ?: if (darkTheme) darkColorScheme() else lightColorScheme()
  MaterialTheme(colorScheme = colors, content = content)
}
