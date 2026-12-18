package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable

/** The application never hides the status bar on iOS. */
@Composable internal actual fun stableStatusBars(): WindowInsets = WindowInsets.statusBars
