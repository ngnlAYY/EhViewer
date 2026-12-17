package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.Indication
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.awaitCancellation

/**
 * A check box followed by its [label]; the whole row toggles. [indication] is the row's tap
 * feedback.
 */
@Composable
fun LabeledCheckbox(
  checked: Boolean,
  onCheckedChange: (Boolean) -> Unit,
  label: String,
  modifier: Modifier = Modifier,
  indication: Indication? = LocalIndication.current,
) {
  Row(
    modifier =
      modifier
        .clip(MaterialTheme.shapes.small)
        .clickable(
          interactionSource = remember { MutableInteractionSource() },
          indication = indication,
        ) {
          onCheckedChange(!checked)
        }
        .padding(end = 12.dp),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Checkbox(checked = checked, onCheckedChange = onCheckedChange)
    Text(text = label)
  }
}

/**
 * A row of a list of choices: [text] in the title style, in the primary color with a check mark
 * when [checked].
 */
@Composable
fun CheckableItem(text: String, checked: Boolean, modifier: Modifier = Modifier) {
  val style = MaterialTheme.typography.titleMedium
  val checkedColor = MaterialTheme.colorScheme.primary
  ListItem(
    headlineContent = {
      Text(text = text, style = if (checked) style.copy(color = checkedColor) else style)
    },
    modifier = modifier,
    trailingContent =
      if (checked) {
        { Icon(Icons.Default.Check, contentDescription = null, tint = checkedColor) }
      } else {
        null
      },
    colors = ListItemDefaults.colors(containerColor = Color.Transparent),
  )
}

/**
 * A selectable card wrapper: holds a hover interaction layer and shows a check mark at the top end
 * while [checked].
 */
@Composable
fun CheckedItem(
  checked: Boolean,
  modifier: Modifier = Modifier,
  markModifier: Modifier = Modifier,
  content: @Composable (MutableInteractionSource) -> Unit,
) {
  val source = remember { MutableInteractionSource() }
  LaunchedEffect(checked) {
    if (checked) {
      val enter = HoverInteraction.Enter()
      source.emit(enter)
      try {
        awaitCancellation()
      } finally {
        source.tryEmit(HoverInteraction.Exit(enter))
      }
    }
  }
  Box(modifier) {
    content(source)
    if (checked) {
      Icon(
        Icons.Default.CheckCircle,
        contentDescription = null,
        modifier = Modifier.align(Alignment.TopEnd).then(markModifier),
      )
    }
  }
}
