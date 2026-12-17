package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State

/**
 * Registers system Back while [enabled], calls [onBack] when the gesture completes and returns a
 * [State] holding the progress of a predictive gesture in progress, 0 when there is none.
 */
@Composable internal expect fun backProgress(enabled: Boolean, onBack: () -> Unit): State<Float>
