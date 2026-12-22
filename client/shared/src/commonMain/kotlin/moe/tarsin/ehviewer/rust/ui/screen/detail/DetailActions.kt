package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailRating
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.GalleryDetailScreenInterface

/** The test tag of the read button. */
const val DETAIL_READ_TAG = "detail-read"

/** The test tag of the download button. */
const val DETAIL_DOWNLOAD_TAG = "detail-download"

/** The test tag of the favorite button. */
const val DETAIL_FAVORITE_TAG = "detail-favorite"

/** The test tag of the similar galleries button. */
const val DETAIL_SIMILAR_TAG = "detail-similar"

/** The test tag of the archive button. */
const val DETAIL_ARCHIVE_TAG = "detail-archive"

/** The test tag of the torrent button. */
const val DETAIL_TORRENT_TAG = "detail-torrent"

/** The test tag of the rating. */
const val DETAIL_RATING_TAG = "detail-rating"

/** The test tag of the newer version at [index]. */
fun newerVersionTag(index: Int): String = "detail-newer-$index"

/** The test tag of the card that offers the newer versions. */
const val DETAIL_NEWER_TAG = "detail-newer"

/** The read and download buttons, stacked when [tall] and side by side otherwise. */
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

/** The card that offers the newer versions of the gallery; a tap lists them. */
@Composable
internal fun NewerVersions(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  var choosing by remember { mutableStateOf(false) }
  Box(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    OutlinedCard(
      onClick = { choosing = true },
      modifier = Modifier.fillMaxWidth().height(NewerCardHeight).testTag(DETAIL_NEWER_TAG),
      border = transparentCardBorder(),
    ) {}
    Text(page.newerText)
  }
  if (choosing) {
    SelectItemDialog(
      rows = page.newerVersions,
      onDismissRequest = { choosing = false },
      onPick = { index ->
        choosing = false
        screen.newerVersion(index.toUInt())
      },
      rowTag = ::newerVersionTag,
    )
  }
}

/** The height of the card that offers the newer versions. */
private val NewerCardHeight = 32.dp

/** The favorite, similar, archive and torrent buttons with their labels. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ActionRow(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  // The row fills the window and centers its buttons; labels too wide for it scroll sideways.
  Row(
    modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
    horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
  ) {
    ActionColumn(page.favoriteText) {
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

@Composable
private fun ActionColumn(label: String, button: @Composable () -> Unit) {
  Column(horizontalAlignment = Alignment.CenterHorizontally) {
    button()
    Text(label, style = MaterialTheme.typography.bodyLarge)
  }
}

/** The stars and the text of the rating; a tap asks for one's own. */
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
