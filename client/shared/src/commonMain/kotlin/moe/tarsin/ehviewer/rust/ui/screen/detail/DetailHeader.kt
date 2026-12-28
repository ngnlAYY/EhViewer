package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.GalleryDetailScreenInterface
import uniffi.ehviewer.InfoCard

const val DETAIL_CATEGORY_TAG = "detail-category"

const val DETAIL_BLOCK_UPLOADER_TAG = "detail-block-uploader"

const val DETAIL_INFO_TAG = "detail-info"

private val CoverHeight = 192.dp

private val CoverWidth = 128.dp

private val ButtonsWidth = 192.dp

private val CardWidth = 480.dp

@Composable
internal fun DetailHeader(
  content: DetailContent,
  screen: GalleryDetailScreenInterface,
  expanded: Boolean,
  modifier: Modifier = Modifier,
) {
  Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(60.dp)) {
    OutlinedCard(
      Modifier.then(if (expanded) Modifier.width(CardWidth) else Modifier.fillMaxWidth())
    ) {
      Row(Modifier.height(CoverHeight)) {
        ThumbnailImage(
          key = content.cover,
          modifier =
            Modifier.width(CoverWidth)
              .height(CoverHeight)
              .clip(RoundedCornerShape(12.dp))
              .background(MaterialTheme.colorScheme.surfaceVariant),
        )
        Column(
          Modifier.weight(1f).height(CoverHeight).padding(8.dp),
          verticalArrangement = Arrangement.SpaceBetween,
          horizontalAlignment = Alignment.End,
        ) {
          content.info?.let { Facts(it, onClick = screen::info) }
          AssistChip(
            onClick = screen::category,
            label = { ChipLabel(content.category.label) },
            modifier = Modifier.testTag(DETAIL_CATEGORY_TAG),
            leadingIcon = {
              Icon(
                EhIcons.Label,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
              )
            },
          )
          if (content.uploader.isNotEmpty()) {
            AssistChip(
              onClick = screen::uploader,
              label = { ChipLabel(content.uploader) },
              leadingIcon = {
                Icon(
                  EhIcons.NoAccounts,
                  contentDescription = null,
                  modifier =
                    Modifier.clickable(onClick = screen::blockUploader)
                      .testTag(DETAIL_BLOCK_UPLOADER_TAG),
                  tint = MaterialTheme.colorScheme.primary,
                )
              },
            )
          }
        }
      }
    }
    if (expanded) {
      Column(Modifier.width(ButtonsWidth), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        DetailButtons(content, screen, tall = true)
      }
    }
  }
}

@Composable
private fun ChipLabel(text: String) {
  Text(text, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

@Composable
private fun Facts(info: InfoCard, onClick: () -> Unit) {
  Surface(
    onClick = onClick,
    modifier = Modifier.testTag(DETAIL_INFO_TAG),
    shape = MaterialTheme.shapes.large,
    color = MaterialTheme.colorScheme.surfaceContainerHighest,
  ) {
    Column(
      Modifier.width(IntrinsicSize.Max).padding(horizontal = 8.dp, vertical = 6.dp),
      verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
      Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Fact(info.language)
        Fact(info.size, Modifier.padding(start = 16.dp))
      }
      Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Row(verticalAlignment = Alignment.CenterVertically) {
          Icon(Icons.Default.Favorite, contentDescription = null, Modifier.size(16.dp))
          Fact(info.favored, Modifier.padding(start = 4.dp))
        }
        Fact(info.pages, Modifier.padding(start = 16.dp))
      }
      Fact(info.posted)
    }
  }
}

@Composable
private fun Fact(text: String, modifier: Modifier = Modifier) {
  Text(
    text,
    modifier,
    style = MaterialTheme.typography.labelLarge,
  )
}
