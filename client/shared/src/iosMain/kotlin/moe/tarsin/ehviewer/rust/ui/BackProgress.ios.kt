package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable

/** The system has no Back gesture on iOS; the app bar's up button is the way back. */
@Composable internal actual fun backProgress(enabled: Boolean, onBack: () -> Unit): Float = 0f
