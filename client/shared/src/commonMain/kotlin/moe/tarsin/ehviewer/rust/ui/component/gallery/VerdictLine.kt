package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.unit.dp

/**
 * What the comparison of two versions says, with a spinner before it while [checking]. To a screen
 * reader it is one node that says [text], is a running progress while checking and announces a
 * change of the text, such as the verdict that replaces the check.
 */
@Composable
internal fun VerdictLine(text: String, checking: Boolean) {
  Row(
    Modifier.clearAndSetSemantics {
      contentDescription = text
      liveRegion = LiveRegionMode.Polite
      if (checking) progressBarRangeInfo = ProgressBarRangeInfo.Indeterminate
    },
    horizontalArrangement = Arrangement.spacedBy(12.dp),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    if (checking) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
    Text(text, style = MaterialTheme.typography.bodyMedium)
  }
}
