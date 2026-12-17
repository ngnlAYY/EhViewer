package moe.tarsin.ehviewer.rust.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.runtime.Composable

@Composable
internal actual fun platformColorScheme(dark: Boolean, amoled: Boolean): ColorScheme =
  baselineColorScheme(dark, amoled)
