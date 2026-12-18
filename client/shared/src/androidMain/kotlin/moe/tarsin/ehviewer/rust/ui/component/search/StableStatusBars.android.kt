package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.statusBarsIgnoringVisibility
import androidx.compose.runtime.Composable

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal actual fun stableStatusBars(): WindowInsets = WindowInsets.statusBarsIgnoringVisibility
