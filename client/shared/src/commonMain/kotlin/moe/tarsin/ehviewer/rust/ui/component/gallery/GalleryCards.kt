package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material3.Badge
import androidx.compose.material3.Card
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.AlignmentLine
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.ThumbnailKey

/** The width over the height of a thumbnail that has no size yet. */
const val DEFAULT_THUMB_RATIO = 0.67F

/** What a gallery card shows; every text is ready to display. */
data class GalleryCardData(
  val title: String,
  val uploader: String,
  val uploaderDisowned: Boolean = false,
  val rating: Float,
  /** Whether the gallery is a favourite, with the favourite's name or note when it has one. */
  val favorite: Boolean = false,
  val favoriteText: String? = null,
  /**
   * Whether [favoriteText] is the favorites note: in italics and without the favourite mark, the
   * icon before a favourite's name.
   */
  val favoriteNote: Boolean = false,
  val downloaded: Boolean = false,
  /** What the mark of a newer version says to a screen reader; null draws no mark. */
  val newer: String? = null,
  val language: String? = null,
  val pages: String? = null,
  val badge: CategoryColor,
  val posted: String = "",
)

val FavoriteIconColor = Color(0xffff3040)

private const val DISOWNED_ALPHA = 0.5f

@Composable
@ReadOnlyComposable
internal fun uploaderColor(disowned: Boolean): Color =
  if (disowned) LocalContentColor.current.let { it.copy(alpha = it.alpha * DISOWNED_ALPHA) }
  else Color.Unspecified

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun Modifier.cardClick(
  interactionSource: MutableInteractionSource,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
): Modifier {
  val haptics = LocalHapticFeedback.current
  return combinedClickable(
    interactionSource = interactionSource,
    indication = LocalIndication.current,
    onClick = onClick,
    onLongClick = {
      haptics.performHapticFeedback(HapticFeedbackType.LongPress)
      onLongClick()
    },
  )
}

/** The mark of a gallery that has a newer version, which [description] says to a screen reader. */
@Composable
internal fun NewerMark(description: String, modifier: Modifier = Modifier) =
  Icon(
    EhIcons.ArrowCircleUp,
    contentDescription = description,
    modifier = modifier.size(16.dp),
    tint = MaterialTheme.colorScheme.primary,
  )

/** [NewerMark] on a disc that sets it off from a picture below. */
@Composable
private fun NewerBadge(description: String, modifier: Modifier = Modifier) =
  Badge(modifier = modifier.size(24.dp), containerColor = MaterialTheme.colorScheme.surface) {
    NewerMark(description)
  }

@Composable
fun GalleryListItem(
  data: GalleryCardData,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  modifier: Modifier = Modifier,
  interactionSource: MutableInteractionSource = remember { MutableInteractionSource() },
  thumbnail: @Composable (Modifier) -> Unit,
) {
  OutlinedCard(
    modifier = modifier,
    border = transparentCardBorder(),
  ) {
    Row(modifier = Modifier.cardClick(interactionSource, onClick, onLongClick)) {
      // The mark lies on the thumbnail: the rows beside it have no width to spare on a phone.
      Box {
        Card(Modifier.aspectRatio(DEFAULT_THUMB_RATIO)) { thumbnail(Modifier.fillMaxSize()) }
        data.newer?.let { NewerBadge(it, Modifier.align(Alignment.TopStart)) }
      }
      Column(modifier = Modifier.padding(start = 8.dp, top = 2.dp, end = 4.dp, bottom = 4.dp)) {
        Text(
          text = data.title,
          maxLines = 2,
          overflow = TextOverflow.Ellipsis,
          style = MaterialTheme.typography.titleSmall,
        )
        Spacer(modifier = Modifier.weight(1f))
        ProvideTextStyle(MaterialTheme.typography.labelLarge) {
          SharedLine(
            modifier = Modifier.fillMaxWidth(),
            start = {
              Text(
                text = data.uploader,
                color = uploaderColor(data.uploaderDisowned),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
              )
            },
            end = { if (data.favorite) FavoriteLine(data) },
          )
          Row(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            ListRating(rating = data.rating)
            Spacer(modifier = Modifier.weight(1f))
            if (data.downloaded) {
              Icon(EhIcons.Download, contentDescription = null, modifier = Modifier.size(16.dp))
            }
            data.language?.let { Text(text = it) }
            data.pages?.let { Text(text = it) }
          }
          Row(verticalAlignment = Alignment.CenterVertically) {
            CategoryChip(data.badge)
            Spacer(modifier = Modifier.weight(1f))
            Text(text = data.posted)
          }
        }
      }
    }
  }
}

/** A favorite's mark and name, or its note. */
@Composable
private fun FavoriteLine(data: GalleryCardData) {
  Row(horizontalArrangement = Arrangement.spacedBy(LineGap)) {
    if (!data.favoriteNote) {
      Icon(
        Icons.Default.Favorite,
        contentDescription = null,
        modifier = Modifier.size(16.dp).align(Alignment.CenterVertically),
      )
    }
    data.favoriteText?.let {
      Text(
        text = it,
        modifier = Modifier.alignByBaseline(),
        fontStyle = if (data.favoriteNote) FontStyle.Italic else null,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
      )
    }
  }
}

private val LineGap = 6.dp

/**
 * [start] at the start of a line and [end], which may be empty, at its end, on a shared baseline.
 * Where the two do not fit whole, each has half of the line and what the other leaves of its half.
 */
@Composable
private fun SharedLine(
  start: @Composable () -> Unit,
  end: @Composable () -> Unit,
  modifier: Modifier = Modifier,
) {
  Layout(listOf(start, end), modifier) { (starts, ends), constraints ->
    val width = constraints.maxWidth
    val first = starts.single()
    val room = if (ends.isEmpty()) width else (width - LineGap.roundToPx()).coerceAtLeast(0)
    val wanted = first.maxIntrinsicWidth(constraints.maxHeight)
    val last = ends.singleOrNull()?.measure(Constraints(maxWidth = maxOf(room / 2, room - wanted)))
    val text = first.measure(Constraints(maxWidth = room - (last?.width ?: 0)))
    // A mark without a name has no baseline; it is centered on the line.
    val lastBaseline = last?.get(FirstBaseline)?.takeIf { it != AlignmentLine.Unspecified }
    val baseline = maxOf(text[FirstBaseline], lastBaseline ?: 0)
    val textTop = baseline - text[FirstBaseline]
    val lastTop = lastBaseline?.let { baseline - it }
    val height = maxOf(textTop + text.height, (lastTop ?: 0) + (last?.height ?: 0))
    layout(width, height) {
      text.placeRelative(0, textTop)
      last?.placeRelative(width - last.width, lastTop ?: ((height - last.height) / 2))
    }
  }
}

/**
 * The thumbnail [key] of a [GalleryGridItem]: as wide as the card and as tall as its picture asks,
 * within [RATIO_MIN] and [RATIO_MAX]. Until the picture is known the card takes [ratio], the shape
 * the list tells, or [DEFAULT_THUMB_RATIO] when [ratio] is 0. [shapes] keeps the shape of every
 * picture that loaded, so a card that comes back takes its height at once.
 */
@Composable
fun GalleryGridThumbnail(
  key: ThumbnailKey,
  ratio: Float,
  shapes: MutableMap<ThumbnailKey, Float>,
  modifier: Modifier = Modifier,
) {
  val loader = LocalThumbnailLoader.current
  var shape by
    remember(key, loader) {
      mutableFloatStateOf(
        shapes[key]
          ?: loader.cached(key)?.gridRatio()
          ?: if (ratio > 0f) ratio.coerceIn(RATIO_MIN, RATIO_MAX) else DEFAULT_THUMB_RATIO
      )
    }
  ThumbnailImage(
    key,
    modifier.fillMaxWidth().aspectRatio(shape),
    onLoaded = {
      shape = it.gridRatio()
      shapes[key] = shape
    },
  )
}

private fun ImageBitmap.gridRatio(): Float =
  (width.toFloat() / height).coerceIn(RATIO_MIN, RATIO_MAX)

@Composable
fun GalleryGridItem(
  data: GalleryCardData,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  modifier: Modifier = Modifier,
  interactionSource: MutableInteractionSource = remember { MutableInteractionSource() },
  thumbnail: @Composable () -> Unit,
) {
  ElevatedCard(modifier = modifier) {
    Box(modifier = Modifier.cardClick(interactionSource, onClick, onLongClick)) {
      thumbnail()
      val color = categoryColor(data.badge)
      Badge(
        modifier = Modifier.align(Alignment.TopEnd).widthIn(min = 32.dp).height(24.dp),
        containerColor = color,
        contentColor = categoryTextColor(color),
      ) {
        data.pages?.let { Text(text = it) }
        if (data.pages != null && data.language != null) Spacer(modifier = Modifier.width(4.dp))
        data.language?.let { Text(text = it) }
      }
      // The category badge grows from the top end over the whole width of a narrow card.
      data.newer?.let { NewerBadge(it, Modifier.align(Alignment.BottomStart)) }
      if (data.favorite) {
        Icon(
          imageVector = Icons.Default.Favorite,
          contentDescription = null,
          modifier = Modifier.align(Alignment.BottomEnd).padding(2.dp),
          tint = FavoriteIconColor,
        )
      }
    }
  }
}
