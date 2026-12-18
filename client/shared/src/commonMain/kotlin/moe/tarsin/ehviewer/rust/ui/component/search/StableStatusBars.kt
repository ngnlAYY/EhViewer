package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.Composable

/**
 * The status bar's insets, the same while the bar is hidden as while it shows. A screen laid out by
 * them keeps its place while the bar returns, as it does after the reader.
 */
@Composable internal expect fun stableStatusBars(): WindowInsets
