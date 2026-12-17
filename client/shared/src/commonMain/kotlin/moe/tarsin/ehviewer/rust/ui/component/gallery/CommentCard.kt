package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import moe.tarsin.ehviewer.rust.ui.image.rememberPicture
import uniffi.ehviewer.BodyRun
import uniffi.ehviewer.CommentCard

/**
 * The text of the comment [card]: its runs with their styles and links, its images in the places
 * [commentImages] fills, the vote score after them and the time of the last edit below. [onLink]
 * gets the address of a tapped link.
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
      for ((index, run) in card.body.withIndex()) {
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
          is BodyRun.Image -> if (run.shows) appendInlineContent(imageId(index), IMAGE_TEXT)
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

/** The test tag of the image of a comment at [address]. */
fun commentImageTag(address: String) = "comment-image:$address"

/** The text that stands for an image in the comment's text. */
private const val IMAGE_TEXT = "\uFFFC"

private fun imageId(index: Int) = "image$index"

/** Whether the image takes any room. */
private val BodyRun.Image.shows: Boolean
  get() = width > 0u && height > 0u

/**
 * The images of the comment [card] for its text: each takes the pixels Rust gives it, its bottom on
 * the bottom of the text, and the picture stretches over that box once it loaded. An image inside a
 * link opens it through [onLink].
 */
@Composable
fun commentImages(card: CommentCard, onLink: (String) -> Unit): Map<String, InlineTextContent> {
  val density = LocalDensity.current
  return remember(card, density, onLink) {
    buildMap {
      for ((index, run) in card.body.withIndex()) {
        if (run !is BodyRun.Image || !run.shows) continue
        val placeholder =
          with(density) {
            Placeholder(
              run.width.toInt().toSp(),
              run.height.toInt().toSp(),
              PlaceholderVerticalAlign.TextBottom,
            )
          }
        put(imageId(index), InlineTextContent(placeholder) { CommentImage(run, onLink) })
      }
    }
  }
}

@Composable
private fun CommentImage(image: BodyRun.Image, onLink: (String) -> Unit) {
  val picture = rememberPicture(image.url).value
  val link = image.link
  val modifier =
    Modifier.fillMaxSize()
      .testTag(commentImageTag(image.url))
      .then(if (link == null) Modifier else Modifier.clickable { onLink(link) })
  if (picture == null) {
    Box(modifier)
  } else {
    Image(picture, contentDescription = null, modifier, contentScale = ContentScale.FillBounds)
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
 * A comment: the commenter and the time above the text, which ends with an ellipsis past
 * [maxLines]. A tap on the card is [onClick], one on the commenter [onAuthor]; a tap on a link goes
 * to [onLink].
 */
@Composable
fun CommentCardView(
  card: CommentCard,
  onClick: () -> Unit,
  onAuthor: () -> Unit,
  onLink: (String) -> Unit,
  modifier: Modifier = Modifier,
  maxLines: Int = Int.MAX_VALUE,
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
        overflow = TextOverflow.Ellipsis,
        maxLines = maxLines,
        inlineContent = commentImages(card, onLink),
      )
    }
  }
}
