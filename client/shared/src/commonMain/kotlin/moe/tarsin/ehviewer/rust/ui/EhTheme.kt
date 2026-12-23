package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import moe.tarsin.ehviewer.rust.ui.component.LocalAnimateItems
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.ThemeSnapshot

/** The theme settings before Rust has answered. */
val DefaultThemeSnapshot =
  ThemeSnapshot(
    darkMode = DarkMode.FOLLOW_SYSTEM,
    blackDarkTheme = false,
    harmonizeCategoryColor = true,
    animateItems = true,
  )

val LocalHarmonizeCategoryColor = staticCompositionLocalOf { true }

@Composable
fun EhTheme(
  settings: ThemeSnapshot = DefaultThemeSnapshot,
  content: @Composable () -> Unit,
) {
  val dark =
    when (settings.darkMode) {
      DarkMode.LIGHT -> false
      DarkMode.DARK -> true
      DarkMode.FOLLOW_SYSTEM -> isSystemInDarkTheme()
    }
  MaterialTheme(
    colorScheme = platformColorScheme(dark, settings.blackDarkTheme),
    motionScheme = EhMotionScheme,
  ) {
    CompositionLocalProvider(
      LocalContentColor provides MaterialTheme.colorScheme.onBackground,
      LocalHarmonizeCategoryColor provides settings.harmonizeCategoryColor,
      LocalAnimateItems provides settings.animateItems,
      content = content,
    )
  }
}
