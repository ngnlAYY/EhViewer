package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import uniffi.ehviewer.DetailUpdateCard

const val UPDATE_CARD_BUTTON_TAG = "update-card-button"

/**
 * The card of a detail page that offers an update: its title, the verdict and the button, which
 * calls [onUpdate]. A tap elsewhere on it calls [onClick]; without one the card takes no taps.
 */
@Composable
fun UpdateCard(
  card: DetailUpdateCard,
  onClick: (() -> Unit)?,
  onUpdate: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val colors =
    CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)
  if (onClick == null) {
    Card(modifier = modifier.fillMaxWidth(), colors = colors) { Content(card, onUpdate) }
  } else {
    Card(
      onClick = onClick,
      modifier = modifier.fillMaxWidth().semantics { role = Role.Button },
      colors = colors,
    ) {
      Content(card, onUpdate)
    }
  }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Content(card: DetailUpdateCard, onUpdate: () -> Unit) {
  Column(
    Modifier.fillMaxWidth().padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 8.dp),
    verticalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    Text(card.title, style = MaterialTheme.typography.titleMedium)
    card.verdict?.let { VerdictLine(it, card.checking) }
    FilledTonalButton(
      onClick = onUpdate,
      modifier = Modifier.align(Alignment.End).testTag(UPDATE_CARD_BUTTON_TAG),
      shapes = ButtonDefaults.shapes(),
    ) {
      Text(card.button)
    }
  }
}
