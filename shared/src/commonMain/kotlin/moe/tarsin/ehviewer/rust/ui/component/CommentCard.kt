package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.ehviewer.BodyRun
import uniffi.ehviewer.CommentCard

/**
 * The text of the comment [card]: its runs with their styles and links, the vote score after them
 * and the time of the last edit below. [onLink] gets the address of a tapped link.
 */
@Composable
fun commentText(card: CommentCard, onLink: (String) -> Unit): AnnotatedString {
  val linkStyle =
    TextLinkStyles(
      SpanStyle(
        color = MaterialTheme.colorScheme.primary,
        textDecoration = TextDecoration.Underline,
      )
    )
  val faint = MaterialTheme.colorScheme.onSurfaceVariant
  return remember(card, linkStyle, faint, onLink) {
    buildAnnotatedString {
      for (run in card.body) {
        when (run) {
          is BodyRun.Text -> {
            val style =
              SpanStyle(
                fontWeight = if (run.bold) FontWeight.Bold else null,
                fontStyle = if (run.italic) FontStyle.Italic else null,
                textDecoration = decoration(run.underline, run.strike),
              )
            val link = run.link
            if (link == null) {
              withStyle(style) { append(run.text) }
            } else {
              withLink(LinkAnnotation.Clickable(link, linkStyle) { onLink(link) }) {
                withStyle(style) { append(run.text) }
              }
            }
          }
          is BodyRun.Image ->
            withLink(LinkAnnotation.Clickable(run.url, linkStyle) { onLink(run.url) }) {
              append(run.url)
            }
        }
      }
      val small = SpanStyle(color = faint, fontSize = 12.sp, fontWeight = FontWeight.Bold)
      if (card.score.isNotEmpty()) {
        append("  ")
        withStyle(small) { append(card.score) }
      }
      if (card.edited.isNotEmpty()) {
        append("\n\n")
        withStyle(small) { append(card.edited) }
      }
    }
  }
}

private fun decoration(underline: Boolean, strike: Boolean): TextDecoration? =
  when {
    underline && strike ->
      TextDecoration.combine(listOf(TextDecoration.Underline, TextDecoration.LineThrough))
    underline -> TextDecoration.Underline
    strike -> TextDecoration.LineThrough
    else -> null
  }

private inline fun <R : Any> AnnotatedString.Builder.withLink(
  link: LinkAnnotation,
  block: AnnotatedString.Builder.() -> R,
): R {
  val index = pushLink(link)
  try {
    return block()
  } finally {
    pop(index)
  }
}

/**
 * A comment: the commenter and the time above the text. A tap on the card is [onClick], one on the
 * commenter [onAuthor]; a tap on a link goes to [onLink].
 */
@Composable
fun CommentCardView(
  card: CommentCard,
  onClick: () -> Unit,
  onAuthor: () -> Unit,
  onLink: (String) -> Unit,
  modifier: Modifier = Modifier,
) {
  Surface(
    modifier = modifier.fillMaxWidth(),
    shape = MaterialTheme.shapes.large,
    color = MaterialTheme.colorScheme.surfaceContainerHighest,
    onClick = onClick,
  ) {
    Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
      Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(
          card.user,
          Modifier.clickable(onClick = onAuthor),
          style = MaterialTheme.typography.titleSmall,
        )
        Text(card.time, style = MaterialTheme.typography.labelLarge)
      }
      Text(
        commentText(card, onLink),
        Modifier.padding(top = 10.dp, bottom = 1.dp),
        style =
          MaterialTheme.typography.bodyMedium.copy(lineHeight = 16.5.sp, letterSpacing = 0.sp),
      )
    }
  }
}
