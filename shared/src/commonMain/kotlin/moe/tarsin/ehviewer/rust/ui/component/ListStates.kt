package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** The screen of an empty list: a large [icon] over [text]. */
@Composable
fun EmptyState(
  text: String,
  modifier: Modifier = Modifier,
  icon: ImageVector = EhIcons.History,
) {
  Column(
    modifier = modifier.fillMaxSize().padding(horizontal = 16.dp),
    verticalArrangement = Arrangement.Center,
    horizontalAlignment = Alignment.CenterHorizontally,
  ) {
    Icon(
      imageVector = icon,
      contentDescription = null,
      modifier = Modifier.padding(16.dp).size(120.dp),
      tint = MaterialTheme.colorScheme.primary,
    )
    Text(text = text, style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center)
  }
}

/**
 * The screen of a failed list: a large sad icon over [text]. [modifier] shapes the column of the
 * icon and the text, which the screen centers.
 */
@Composable
fun ErrorTip(text: String, modifier: Modifier = Modifier) {
  Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
      Icon(
        imageVector = EhIcons.SentimentDissatisfied,
        contentDescription = null,
        modifier = Modifier.padding(16.dp).size(120.dp),
        tint = MaterialTheme.colorScheme.tertiary,
      )
      Text(text = text, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
    }
  }
}

/** The indicator of a list that is loading. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadingIndicator(modifier: Modifier = Modifier) {
  LinearWavyProgressIndicator(modifier = modifier.fillMaxWidth())
}

/** The indicator of a list whose load failed: the message and a retry button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadFailure(
  message: String,
  retryText: String,
  onRetry: () -> Unit,
  modifier: Modifier = Modifier,
) {
  Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
    Text(text = message)
    Button(onClick = onRetry, shapes = ButtonDefaults.shapes()) { Text(text = retryText) }
  }
}
