package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow

/**
 * Keeps the search field and Rust's search text in step: the text the user types goes to [onTyped];
 * a text Rust sets, such as a picked tag, replaces the field's.
 */
@Composable
fun FollowSearchText(field: TextFieldState, text: String, onTyped: (String) -> Unit) {
  val typed by rememberUpdatedState(onTyped)
  val sent = remember { ArrayDeque<String>() }
  LaunchedEffect(text) {
    if (text in sent) {
      while (sent.removeFirst() != text) {}
    } else {
      sent.clear()
      field.setTextAndPlaceCursorAtEnd(text)
    }
  }
  LaunchedEffect(field) {
    snapshotFlow { field.text.toString() }
      .collect {
        if (sent.lastOrNull() != it && (sent.isNotEmpty() || it != text)) {
          sent.addLast(it)
          typed(it)
        }
      }
  }
}
