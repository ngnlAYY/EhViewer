package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** The test tag of the placeholder of the entry [id]. */
fun placeholderTag(id: ULong): String = "placeholder-$id"

/**
 * A plain screen that shows the entry's [title]; each screen step replaces it with its own screen.
 */
@Composable
fun Placeholder(id: ULong, title: String, modifier: Modifier = Modifier) {
  Box(modifier.fillMaxSize().testTag(placeholderTag(id)), contentAlignment = Alignment.Center) {
    Text(
      title,
      Modifier.padding(16.dp),
      style = MaterialTheme.typography.titleMedium,
    )
  }
}
