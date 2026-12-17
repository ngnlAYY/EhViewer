package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import moe.tarsin.ehviewer.rust.ui.component.LocalAnimateItems
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.ThemeSnapshot

/**
 * The theme settings before Rust has answered: follow the system, no black surfaces, harmonized,
 * animated rows.
 */
val DefaultThemeSnapshot =
  ThemeSnapshot(
    darkMode = DarkMode.FOLLOW_SYSTEM,
    blackDarkTheme = false,
    harmonizeCategoryColor = true,
    animateItems = true,
  )

/** Whether the category badges take the hue of the theme's primary container. */
val LocalHarmonizeCategoryColor = staticCompositionLocalOf { true }

/**
 * The application's Material 3 theme: the platform's colors for the system and the settings in
 * [settings] ([platformColorScheme]), Material 3's typography and shapes, and the motion scheme of
 * [EhMotionScheme]. A non-null [dynamicScheme] replaces the platform's colors.
 */
@Composable
fun EhTheme(
  settings: ThemeSnapshot = DefaultThemeSnapshot,
  dynamicScheme: ColorScheme? = null,
  content: @Composable () -> Unit,
) {
  val dark =
    when (settings.darkMode) {
      DarkMode.LIGHT -> false
      DarkMode.DARK -> true
      DarkMode.FOLLOW_SYSTEM -> isSystemInDarkTheme()
    }
  val colors = dynamicScheme ?: platformColorScheme(dark, settings.blackDarkTheme)
  MaterialTheme(colorScheme = colors, motionScheme = EhMotionScheme) {
    CompositionLocalProvider(
      LocalContentColor provides MaterialTheme.colorScheme.onBackground,
      LocalHarmonizeCategoryColor provides settings.harmonizeCategoryColor,
      LocalAnimateItems provides settings.animateItems,
      content = content,
    )
  }
}
