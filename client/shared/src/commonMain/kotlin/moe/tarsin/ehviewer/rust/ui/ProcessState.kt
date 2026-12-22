package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import kotlin.random.Random

/** Tells the state this process saved from the state an earlier one left. */
internal val processToken: Long = Random.nextLong()

/**
 * The text of a field in a dialog, which outlives the activity and not the process: Rust opens no
 * dialog again, so a text the earlier process saved would turn up in the next dialog.
 */
@Composable
internal fun rememberDialogFieldState(initial: String = ""): TextFieldState =
  key(processToken) { rememberTextFieldState(initial) }
