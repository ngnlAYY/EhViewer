package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconToggleButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailRating
import moe.tarsin.ehviewer.rust.ui.component.gallery.UpdateCard
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.GalleryDetailScreenInterface

const val DETAIL_READ_TAG = "detail-read"

const val DETAIL_DOWNLOAD_TAG = "detail-download"

const val DETAIL_FAVORITE_TAG = "detail-favorite"

const val DETAIL_SIMILAR_TAG = "detail-similar"

const val DETAIL_ARCHIVE_TAG = "detail-archive"

const val DETAIL_TORRENT_TAG = "detail-torrent"

const val DETAIL_RATING_TAG = "detail-rating"

fun newerVersionTag(index: Int): String = "detail-newer-$index"

const val DETAIL_NEWER_TAG = "detail-newer"

const val DETAIL_UPDATE_TAG = "detail-update"

@Composable
internal fun DetailButtons(
  content: DetailContent,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
  tall: Boolean = false,
) {
  if (tall) {
    val layout = Modifier.height(56.dp).fillMaxWidth()
    ReadButton(content, screen, layout)
    DownloadButton(content, screen, layout)
  } else {
    // Side by side the buttons are as tall as they are drawn: 40 dp, more where the font needs it.
    // The touch area stays at the minimum size without the layout reserving it.
    CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 0.dp) {
      Row(
        modifier.fillMaxWidth().padding(horizontal = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
      ) {
        DownloadButton(content, screen, Modifier.weight(1f))
        ReadButton(content, screen, Modifier.weight(1f))
      }
    }
  }
}

@Composable
private fun ReadButton(
  content: DetailContent,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier,
) {
  Button(onClick = screen::read, modifier = modifier.testTag(DETAIL_READ_TAG)) {
    Text(content.readText, maxLines = 1, overflow = TextOverflow.Ellipsis)
  }
}

@Composable
private fun DownloadButton(
  content: DetailContent,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier,
) {
  FilledTonalButton(onClick = screen::download, modifier = modifier.testTag(DETAIL_DOWNLOAD_TAG)) {
    Text(content.downloadText, maxLines = 1, overflow = TextOverflow.Ellipsis)
  }
}

/**
 * What a page says of newer versions: the line that lists them, or the card that offers the update,
 * in place of the line or, on the page of the update itself, under it.
 */
@Composable
internal fun NewerVersions(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  var choosing by remember { mutableStateOf(false) }
  val card = page.update
  val listed = page.newerVersions.isNotEmpty()
  Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    if (listed && card?.replacesLine != true) NewerLine(page.newerText) { choosing = true }
    if (card != null) {
      UpdateCard(
        card = card,
        onClick = if (listed) ({ choosing = true }) else null,
        onUpdate = screen::openUpdate,
        modifier = Modifier.testTag(DETAIL_UPDATE_TAG),
      )
    }
  }
  if (choosing) {
    SelectItemDialog(
      rows = page.newerVersions.map { it.title },
      details = page.newerVersions.map { it.posted },
      onDismissRequest = { choosing = false },
      onPick = { index ->
        choosing = false
        screen.newerVersion(index.toUInt())
      },
      rowTag = ::newerVersionTag,
    )
  }
}

@Composable
private fun NewerLine(text: String, onClick: () -> Unit) {
  // The line is as high as it is drawn; a press still reaches the minimum touch size around it.
  CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 0.dp) {
    OutlinedCard(
      onClick = onClick,
      modifier =
        Modifier.fillMaxWidth()
          .heightIn(min = NewerCardHeight)
          .testTag(DETAIL_NEWER_TAG)
          .semantics { role = Role.Button },
      border = transparentCardBorder(),
    ) {
      Box(
        Modifier.fillMaxWidth().heightIn(min = NewerCardHeight),
        contentAlignment = Alignment.Center,
      ) {
        Text(text)
      }
    }
  }
}

private val NewerCardHeight = 32.dp

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ActionRow(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  // Labels too wide for the window scroll sideways.
  Row(
    modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
    horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
  ) {
    // The name of a favorite's place is the user's, so it has a width to end at.
    // Without a favorite the label is the application's and stays whole.
    val favoriteWidth = if (page.favorited) Modifier.widthIn(max = FavoriteLabelWidth) else Modifier
    ActionColumn(page.favoriteText, favoriteWidth) {
      FilledTonalIconToggleButton(
        checked = page.favorited,
        onCheckedChange = { screen.favorite() },
        modifier = Modifier.testTag(DETAIL_FAVORITE_TAG),
        shapes = IconButtonDefaults.toggleableShapes(),
        colors =
          IconButtonDefaults.filledTonalIconToggleButtonColors(
            checkedContainerColor = MaterialTheme.colorScheme.secondaryContainer,
            checkedContentColor = MaterialTheme.colorScheme.onSecondaryContainer,
          ),
      ) {
        Icon(
          if (page.favorited) Icons.Default.Favorite else Icons.Default.FavoriteBorder,
          contentDescription = null,
        )
      }
    }
    ActionColumn(page.similarText) {
      Round(Icons.Default.Search, DETAIL_SIMILAR_TAG, screen::similar)
    }
    ActionColumn(page.archiveText) {
      Round(EhIcons.FolderZip, DETAIL_ARCHIVE_TAG, screen::archives)
    }
    ActionColumn(page.torrentText) { Round(EhIcons.Magnet, DETAIL_TORRENT_TAG, screen::torrents) }
  }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Round(icon: ImageVector, tag: String, onClick: () -> Unit) {
  FilledIconButton(
    onClick = onClick,
    modifier = Modifier.testTag(tag),
    shapes = IconButtonDefaults.shapes(),
    colors =
      IconButtonDefaults.filledIconButtonColors(
        containerColor = MaterialTheme.colorScheme.tertiaryContainer,
        contentColor = MaterialTheme.colorScheme.onTertiaryContainer,
      ),
  ) {
    Icon(icon, contentDescription = null)
  }
}

private val FavoriteLabelWidth = 144.dp

@Composable
private fun ActionColumn(
  label: String,
  modifier: Modifier = Modifier,
  button: @Composable () -> Unit,
) {
  // Only a wrapped label is aligned: it moves a label of one line by a part of a pixel.
  var wrapped by remember(label) { mutableStateOf(false) }
  Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
    button()
    Text(
      label,
      textAlign = if (wrapped) TextAlign.Center else TextAlign.Unspecified,
      onTextLayout = { wrapped = it.lineCount > 1 },
      maxLines = 2,
      overflow = TextOverflow.Ellipsis,
      style = MaterialTheme.typography.bodyLarge,
    )
  }
}

@Composable
internal fun DetailRatingRow(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  Column(
    modifier
      .fillMaxWidth()
      .clickable(onClick = screen::rate)
      .padding(vertical = 8.dp)
      .testTag(DETAIL_RATING_TAG),
    horizontalAlignment = Alignment.CenterHorizontally,
    verticalArrangement = Arrangement.spacedBy(16.dp),
  ) {
    DetailRating(page.rating)
    Text(page.ratingText, style = MaterialTheme.typography.bodyLarge)
  }
}
