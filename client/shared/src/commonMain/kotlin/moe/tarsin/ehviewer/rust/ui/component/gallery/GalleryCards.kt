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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material3.Badge
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import uniffi.ehviewer.CategoryColor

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
  val language: String? = null,
  val pages: String? = null,
  val badge: CategoryColor,
  val posted: String = "",
)

/** The color of the favourite icon on a thumbnail. */
val FavoriteIconColor = Color(0xffff3040)

/** The card of the list's detail mode: the thumbnail, then title, uploader, rating and badges. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun GalleryListItem(
  data: GalleryCardData,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  modifier: Modifier = Modifier,
  interactionSource: MutableInteractionSource = remember { MutableInteractionSource() },
  thumbnail: @Composable (Modifier) -> Unit,
) {
  val haptics = LocalHapticFeedback.current
  OutlinedCard(
    modifier = modifier,
    border = transparentCardBorder(),
  ) {
    Row(
      modifier =
        Modifier.combinedClickable(
          interactionSource = interactionSource,
          indication = LocalIndication.current,
          onClick = onClick,
          onLongClick = {
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            onLongClick()
          },
        )
    ) {
      thumbnail(Modifier.aspectRatio(DEFAULT_THUMB_RATIO))
      Column(modifier = Modifier.padding(start = 8.dp, top = 2.dp, end = 4.dp, bottom = 4.dp)) {
        Text(
          text = data.title,
          maxLines = 2,
          overflow = TextOverflow.Ellipsis,
          style = MaterialTheme.typography.titleSmall,
        )
        Spacer(modifier = Modifier.weight(1f))
        ProvideTextStyle(MaterialTheme.typography.labelLarge) {
          Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
              text = data.uploader,
              modifier = Modifier.alignByBaseline(),
              color =
                if (data.uploaderDisowned)
                  LocalContentColor.current.let { it.copy(alpha = it.alpha * 0.5f) }
                else Color.Unspecified,
            )
            Spacer(modifier = Modifier.weight(1f))
            if (data.favorite) {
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
                )
              }
            }
          }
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

/** The card of the list's thumbnail mode: the thumbnail with the badge and the favourite mark. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun GalleryGridItem(
  data: GalleryCardData,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  modifier: Modifier = Modifier,
  interactionSource: MutableInteractionSource = remember { MutableInteractionSource() },
  thumbnail: @Composable () -> Unit,
) {
  val haptics = LocalHapticFeedback.current
  ElevatedCard(modifier = modifier) {
    Box(
      modifier =
        Modifier.combinedClickable(
          interactionSource = interactionSource,
          indication = LocalIndication.current,
          onClick = onClick,
          onLongClick = {
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            onLongClick()
          },
        )
    ) {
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
