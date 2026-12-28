package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.gallery.CategoryChip
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.ListRating
import moe.tarsin.ehviewer.rust.ui.component.gallery.NewerMark
import moe.tarsin.ehviewer.rust.ui.component.gallery.PillGap
import moe.tarsin.ehviewer.rust.ui.component.gallery.PillTarget
import moe.tarsin.ehviewer.rust.ui.component.gallery.UpdatePill
import moe.tarsin.ehviewer.rust.ui.component.gallery.cardClick
import moe.tarsin.ehviewer.rust.ui.component.gallery.pillLabelFits
import moe.tarsin.ehviewer.rust.ui.component.gallery.pillLines
import moe.tarsin.ehviewer.rust.ui.component.gallery.uploaderColor
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import uniffi.ehviewer.DownloadsButton
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsProgress

fun downloadTag(gid: Long): String = "download-$gid"

fun downloadButtonTag(gid: Long): String = "download-button-$gid"

fun downloadCoverTag(gid: Long): String = "download-cover-$gid"

fun downloadPillTag(gid: Long): String = "download-pill-$gid"

fun downloadCheckTag(gid: Long): String = "download-check-$gid"

private fun DownloadsButton.icon(): ImageVector =
  when (this) {
    DownloadsButton.STOP -> EhIcons.Pause
    DownloadsButton.DONE -> EhIcons.DownloadDone
    DownloadsButton.START -> Icons.Default.PlayArrow
  }

/** The width of the five stars of a list card. */
private val StarsWidth = 84.dp

/** The padding of a [CategoryChip] at the start and the end of its label. */
private val ChipPadding = 16.dp

/** What surrounds the text column beside the cover: its padding at the start and the end. */
private val ColumnPadding = 12.dp

/**
 * Whether the bottom row of a card [width] wide and [height] high holds the pill with its label
 * [text] between the rating with the [category] chip and the button.
 */
@Composable
private fun pillFits(width: Dp, height: Dp, category: String, text: String): Boolean {
  val measurer = rememberTextMeasurer()
  val style = MaterialTheme.typography.labelLarge
  val label = with(LocalDensity.current) { measurer.measure(category, style).size.width.toDp() }
  val facts = maxOf(StarsWidth, label + ChipPadding)
  val column = width - height * DEFAULT_THUMB_RATIO - ColumnPadding
  return pillLabelFits(text, column - facts - PillTarget, pillLines())
}

/**
 * The card of a download. While [selecting], the cover, the pill and the button are not clickable.
 * The pill of an update stands before the button; on a card whose bottom row has no room for its
 * label, as on a narrow window or with a large font, it lies at the bottom of the cover.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DownloadCard(
  card: DownloadsCard,
  selecting: Boolean,
  interactionSource: MutableInteractionSource,
  onClick: () -> Unit,
  onLongClick: () -> Unit,
  onCover: () -> Unit,
  onButton: () -> Unit,
  onUpdate: () -> Unit,
  modifier: Modifier = Modifier,
  cover: @Composable (Modifier) -> Unit,
) {
  BoxWithConstraints(modifier) {
    val pill = card.update
    val beside = pill != null && pillFits(maxWidth, maxHeight, card.badge.label, pill.text)
    val update: @Composable (Modifier, Int) -> Unit = { slot, lines ->
      if (pill != null) {
        UpdatePill(
          text = pill.text,
          mark = card.newer,
          onClick = onUpdate.takeUnless { selecting },
          tag = downloadPillTag(card.gid),
          modifier = slot,
          lines = lines,
        )
      }
    }
    OutlinedCard(
      modifier = Modifier.fillMaxSize(),
      border = transparentCardBorder(),
    ) {
      Row(modifier = Modifier.cardClick(interactionSource, onClick, onLongClick)) {
        Box {
          if (selecting) {
            Card { cover(Modifier.aspectRatio(DEFAULT_THUMB_RATIO).fillMaxSize()) }
          } else {
            Card(onClick = onCover, modifier = Modifier.testTag(downloadCoverTag(card.gid))) {
              cover(Modifier.aspectRatio(DEFAULT_THUMB_RATIO).fillMaxSize())
            }
          }
          if (!beside) {
            // Sized by the cover, so the label never widens it. The cover is higher than the
            // bottom row, which leaves the label one line more.
            Box(Modifier.matchParentSize(), contentAlignment = Alignment.BottomCenter) {
              // The pill keeps a gap before itself; the same one after it centers it.
              update(Modifier.padding(end = PillGap), pillLines() + 1)
            }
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
            if (beside) {
              update(Modifier.weight(1f).align(Alignment.CenterVertically), pillLines())
            } else {
              Spacer(modifier = Modifier.weight(1f))
              if (pill == null) {
                card.newer?.let { NewerMark(it, Modifier.align(Alignment.CenterVertically)) }
              }
            }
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
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Progress(card: DownloadsCard) {
  when (val progress = card.progress) {
    DownloadsProgress.Idle ->
      ProvideTextStyle(MaterialTheme.typography.labelLarge) {
        Row {
          Text(
            text = card.uploader,
            modifier = Modifier.weight(1f).alignByBaseline(),
            color = uploaderColor(card.disowned),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
          )
          Text(
            text = card.status,
            modifier = Modifier.alignByBaseline(),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
          )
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
