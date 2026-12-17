package moe.tarsin.ehviewer.rust.ui

import android.app.WallpaperManager
import android.content.Context
import android.os.Build
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import com.materialkolor.dynamicColorScheme

@Composable
internal actual fun platformColorScheme(dark: Boolean, amoled: Boolean): ColorScheme {
  val context = LocalContext.current
  return when {
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
      if (dark) dynamicDarkColorScheme(context).amoled(amoled) else dynamicLightColorScheme(context)
    else -> {
      val palette = remember { wallpaperPalette(context) }
      if (palette == null) {
        baselineColorScheme(dark, amoled)
      } else {
        dynamicColorScheme(
          primary = palette.primary,
          isDark = dark,
          isAmoled = amoled,
          secondary = palette.secondary,
          tertiary = palette.tertiary,
        )
      }
    }
  }
}

/** The colors the system extracts from the wallpaper. */
private class WallpaperPalette(val primary: Color, val secondary: Color?, val tertiary: Color?)

/** The system wallpaper's palette; Android 8.1 and later extract one. */
private fun wallpaperPalette(context: Context): WallpaperPalette? {
  if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O_MR1) return null
  val colors =
    WallpaperManager.getInstance(context)?.getWallpaperColors(WallpaperManager.FLAG_SYSTEM)
      ?: return null
  return WallpaperPalette(
    Color(colors.primaryColor.toArgb()),
    colors.secondaryColor?.toArgb()?.let(::Color),
    colors.tertiaryColor?.toArgb()?.let(::Color),
  )
}
