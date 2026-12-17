package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.Composable

/**
 * Draws the status bar's icons dark ([dark]) or light while this is in the composition, and puts
 * the previous appearance back when it leaves.
 */
@Composable internal expect fun StatusBarIcons(dark: Boolean)
