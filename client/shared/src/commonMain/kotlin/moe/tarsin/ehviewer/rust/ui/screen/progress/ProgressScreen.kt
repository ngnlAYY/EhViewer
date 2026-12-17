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
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons

/** The test tag of the progress screen's content. */
const val PROGRESS_TAG = "progress-screen"

/**
 * The screen that resolves a link to a page of a gallery: a spinner while the site is asked for the
 * gallery's token, then the error, which a tap asks again. The gallery's detail replaces the screen
 * once the token arrives; the navigator does that.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ProgressScreen(session: ProgressSession, modifier: Modifier = Modifier) {
  val snapshot by session.snapshots.collectAsState(remember(session) { session.read() })
  val error = snapshot?.error
  Box(modifier.fillMaxSize().testTag(PROGRESS_TAG), contentAlignment = Alignment.Center) {
    if (error != null) {
      Column(
        Modifier.clickable(onClick = session::retry),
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
