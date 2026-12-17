package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State

private val ZeroBackProgress =
  object : State<Float> {
    override val value: Float
      get() = 0f
  }

/** The system has no Back gesture on iOS; the app bar's up button is the way back. */
@Composable
internal actual fun backProgress(enabled: Boolean, onBack: () -> Unit): State<Float> =
  ZeroBackProgress
