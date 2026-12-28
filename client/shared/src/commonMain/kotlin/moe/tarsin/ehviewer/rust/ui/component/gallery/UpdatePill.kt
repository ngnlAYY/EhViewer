package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons

/** The smallest side of the area that takes the pill's taps. */
internal val PillTarget = 48.dp

/** The margin before the pill. */
internal val PillGap = 4.dp

/** What surrounds the label: the margin before the pill, its padding, the arrow and the gap. */
private val AroundLabel = 36.dp

/** Above this font scale two lines of the label are higher than the row of a list card. */
private const val TWO_LINE_SCALE = 1.3f

/**
 * The tonal pill of a list card whose gallery has a newer version: the arrow and [text]. It lies at
 * the end of the room [modifier] gives it and, when the label does not fit that whole, is the arrow
 * alone, which then says the label. [mark] is what a screen reader says of the arrow. Without
 * [onClick] it takes no taps and reads as part of what surrounds it.
 */
@Composable
fun UpdatePill(
  text: String,
  mark: String?,
  onClick: (() -> Unit)?,
  tag: String,
  modifier: Modifier = Modifier,
  lines: Int = pillLines(),
) {
  BoxWithConstraints(modifier, contentAlignment = Alignment.CenterEnd) {
    val style = MaterialTheme.typography.labelMedium
    val labelled = pillLabelFits(text, maxWidth, lines)
    val interaction = remember { MutableInteractionSource() }
    val input =
      if (onClick == null) Modifier
      else
        Modifier.clickable(
          interactionSource = interaction,
          indication = null,
          role = Role.Button,
          onClick = onClick,
        )
    // The touch area is larger than the pill, which alone shows the press.
    Box(
      Modifier.testTag(tag).then(input).sizeIn(minWidth = PillTarget, minHeight = PillTarget),
      contentAlignment = Alignment.Center,
    ) {
      Row(
        Modifier.padding(start = PillGap)
          .clip(CircleShape)
          .background(MaterialTheme.colorScheme.secondaryContainer)
          .indication(interaction, ripple())
          .padding(horizontal = 6.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
      ) {
        Icon(
          EhIcons.ArrowCircleUp,
          contentDescription = if (labelled) mark else listOfNotNull(mark, text).joinToString("\n"),
          modifier = Modifier.size(16.dp),
          tint = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        if (labelled) {
          Text(
            text,
            color = MaterialTheme.colorScheme.onSecondaryContainer,
            style = style,
            maxLines = lines,
            overflow = TextOverflow.Ellipsis,
          )
        }
      }
    }
  }
}

/** The lines of the label beside the button: fewer for a large font, whose lines are high. */
@Composable
internal fun pillLines(): Int = if (LocalDensity.current.fontScale > TWO_LINE_SCALE) 1 else 2

/**
 * Whether an [UpdatePill] given [width] shows [text] whole, without a word broken or cut off; it is
 * the arrow alone otherwise.
 */
@Composable
internal fun pillLabelFits(text: String, width: Dp, lines: Int): Boolean {
  val measurer = rememberTextMeasurer()
  val room = with(LocalDensity.current) { (width - AroundLabel).roundToPx() }
  if (room <= 0) return false
  val result =
    measurer.measure(
      text,
      MaterialTheme.typography.labelMedium,
      overflow = TextOverflow.Ellipsis,
      maxLines = lines,
      constraints = Constraints(maxWidth = room),
    )
  return result.multiParagraph.minIntrinsicWidth <= room &&
    !result.isLineEllipsized(result.lineCount - 1)
}
