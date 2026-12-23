package moe.tarsin.ehviewer.rust.ui.screen.progress

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.ProgressScreenInterface
import uniffi.ehviewer.ProgressSnapshot

const val PROGRESS_TAG = "progress-screen"

/**
 * Resolves a link to a page of a gallery. Rust asks the site for the gallery's token and then
 * replaces the screen with the gallery's detail.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ProgressScreen(view: EntryView<ProgressScreenInterface, ProgressSnapshot>) {
  val error = view.shown()?.error
  Box(Modifier.fillMaxSize().testTag(PROGRESS_TAG), contentAlignment = Alignment.Center) {
    if (error != null) {
      Column(
        Modifier.clickable(onClick = view.handle::retry),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
      ) {
        Icon(
          imageVector = EhIcons.SadAndroid,
          contentDescription = null,
          modifier = Modifier.padding(16.dp),
          tint = MaterialTheme.colorScheme.primary,
        )
        Text(text = error, style = MaterialTheme.typography.headlineMedium)
      }
    } else {
      CircularWavyProgressIndicator()
    }
  }
}
