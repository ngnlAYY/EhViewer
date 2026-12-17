package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.gallery.CategoryChip
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.ListRating
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import uniffi.ehviewer.DownloadsButton
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsProgress

/** The test tag of the card of the download [gid]. */
fun downloadTag(gid: Long): String = "download-$gid"

/** The test tag of the button of the card of the download [gid]. */
fun downloadButtonTag(gid: Long): String = "download-button-$gid"

/** The test tag of the cover of the card of the download [gid]. */
fun downloadCoverTag(gid: Long): String = "download-cover-$gid"

/** The test tag of the mark of a selected card of the download [gid]. */
fun downloadCheckTag(gid: Long): String = "download-check-$gid"

private fun DownloadsButton.icon(): ImageVector =
  when (this) {
    DownloadsButton.STOP -> EhIcons.Pause
    DownloadsButton.DONE -> EhIcons.DownloadDone
    DownloadsButton.START -> Icons.Default.PlayArrow
  }

/**
 * The card of a download: the cover, the title, the uploader and state or the progress of a running
 * download, the rating, the category and the button that starts or stops it. [selecting] turns the
 * cover and the button into plain pictures, as a tap then selects.
 */
@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3Api::class)
@Composable
internal fun DownloadCard(
  card: DownloadsCard,
  selecting: Boolean,
  interactionSource: MutableInteractionSource,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  onCover: () -> Unit,
  onButton: () -> Unit,
  modifier: Modifier = Modifier,
  cover: @Composable (Modifier) -> Unit,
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
          indication = androidx.compose.foundation.LocalIndication.current,
          onClick = onClick,
          onLongClick = {
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            onLongClick()
          },
        )
    ) {
      if (selecting) {
        Card { cover(Modifier.aspectRatio(DEFAULT_THUMB_RATIO).fillMaxSize()) }
      } else {
        Card(onClick = onCover, modifier = Modifier.testTag(downloadCoverTag(card.gid))) {
          cover(Modifier.aspectRatio(DEFAULT_THUMB_RATIO).fillMaxSize())
        }
      }
      Column(modifier = Modifier.padding(start = 8.dp, top = 2.dp, end = 4.dp)) {
        Text(
          text = card.title,
          maxLines = 2,
          overflow = TextOverflow.Ellipsis,
          style = MaterialTheme.typography.titleSmall,
        )
        Spacer(modifier = Modifier.weight(1f))
        Progress(card)
        Row {
          Column {
            ListRating(rating = card.rating)
            ProvideTextStyle(MaterialTheme.typography.labelLarge) { CategoryChip(card.badge) }
          }
          Spacer(modifier = Modifier.weight(1f))
          if (selecting) {
            Box(Modifier.offset(4.dp).minimumInteractiveComponentSize()) {
              Icon(card.button.icon(), contentDescription = null)
            }
          } else {
            IconButton(
              onClick = onButton,
              modifier = Modifier.offset(4.dp).testTag(downloadButtonTag(card.gid)),
              shapes = IconButtonDefaults.shapes(),
            ) {
              Icon(card.button.icon(), contentDescription = null)
            }
          }
        }
      }
    }
  }
}

/** The line under the title: the uploader and the state, or the progress of a running download. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Progress(card: DownloadsCard) {
  when (val progress = card.progress) {
    DownloadsProgress.Idle ->
      ProvideTextStyle(MaterialTheme.typography.labelLarge) {
        Row {
          Text(
            text = card.uploader,
            modifier = Modifier.alignByBaseline(),
            color =
              if (card.disowned) LocalContentColor.current.let { it.copy(alpha = it.alpha * 0.5f) }
              else Color.Unspecified,
          )
          Spacer(modifier = Modifier.weight(1f))
          Text(text = card.status, modifier = Modifier.alignByBaseline())
        }
      }
    DownloadsProgress.Preparing ->
      ProvideTextStyle(MaterialTheme.typography.labelMedium) {
        LinearWavyProgressIndicator(modifier = Modifier.fillMaxWidth())
      }
    is DownloadsProgress.Running ->
      ProvideTextStyle(MaterialTheme.typography.labelMedium) {
        Row {
          Text(text = progress.counts)
          Spacer(modifier = Modifier.weight(1f))
          Text(text = progress.speed)
        }
        LinearWavyProgressIndicator(
          progress = { progress.fraction },
          modifier = Modifier.fillMaxWidth(),
        )
      }
  }
}
