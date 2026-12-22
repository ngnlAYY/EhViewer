package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import moe.tarsin.ehviewer.rust.ui.component.SentTexts

/**
 * Keeps the search field and Rust's search text in step: the text the user types goes to [onTyped];
 * a text Rust sets, such as a picked tag, replaces the field's.
 */
@Composable
fun FollowSearchText(field: TextFieldState, text: String, onTyped: (String) -> Unit) {
  val typed by rememberUpdatedState(onTyped)
  val shown by rememberUpdatedState(text)
  val sent = remember { SentTexts() }
  LaunchedEffect(text) { if (!sent.echoes(text)) field.setTextAndPlaceCursorAtEnd(text) }
  LaunchedEffect(field) {
    snapshotFlow { field.text.toString() }
      .collect {
        // Without a text on its way, Rust has what the screen shows.
        if (it != (sent.latest ?: shown)) {
          sent.add(it)
          typed(it)
        }
      }
  }
}
