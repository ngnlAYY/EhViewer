package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconToggleButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.distinctUntilChanged
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalGrid
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.CommentCardView
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.DetailRating
import moe.tarsin.ehviewer.rust.ui.component.transparentCardBorder
import moe.tarsin.ehviewer.rust.ui.image.PreviewImage
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailState
import moe.tarsin.ehviewer.rust.ui.image.rememberPreview
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DetailTag
import uniffi.ehviewer.InfoCard
import uniffi.ehviewer.PreviewState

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

/** The test tag of the category chip. */
const val DETAIL_CATEGORY_TAG = "detail-category"

/** The test tag of the uploader chip. */
const val DETAIL_UPLOADER_TAG = "detail-uploader"

/** The test tag of the uploader chip's block icon. */
const val DETAIL_BLOCK_UPLOADER_TAG = "detail-block-uploader"

/** The test tag of the card of facts. */
const val DETAIL_INFO_TAG = "detail-info"

/** The test tag of the rating. */
const val DETAIL_RATING_TAG = "detail-rating"

/** The test tag of the card of comments. */
const val DETAIL_COMMENTS_TAG = "detail-comments"

/** The test tag of the footer of the card of comments. */
const val DETAIL_COMMENTS_FOOTER_TAG = "detail-comments-footer"

/** The test tag of the error of the page. */
const val DETAIL_ERROR_TAG = "detail-error"

/** The test tag of the spinner of the page. */
const val DETAIL_LOADING_TAG = "detail-loading"

/** The test tag of the tag [value]. */
fun detailTagTag(value: String): String = "detail-tag-$value"

/** The test tag of the row of the tag menu for [name]. */
fun tagActionTag(name: String): String = "tag-action-$name"

/** The test tag of the preview at [position]. */
fun previewTag(position: Int): String = "preview-$position"

/** The test tag of the newer version at [index]. */
fun newerVersionTag(index: Int): String = "detail-newer-$index"

/** The test tag of the card that offers the newer versions. */
const val DETAIL_NEWER_TAG = "detail-newer"

/** The test tag of the failure of the previews. */
const val PREVIEWS_FAILED_TAG = "previews-failed"

/** The height of the cover and of the card around it. */
private val CoverHeight = 192.dp

/** The width of the cover. */
private val CoverWidth = 128.dp

/** The width of the buttons beside the header card. */
private val ButtonsWidth = 192.dp

/** The width of the header card where the window is wide. */
private val CardWidth = 480.dp

/** The lines of a previewed comment's text. */
private const val PREVIEW_COMMENT_LINES = 5

/** The space above a section of the page. */
private val Section = 16.dp

/** The page of a gallery: header, actions, rating, tags, comments and previews. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun GalleryDetailContent(
  content: DetailContent,
  session: GalleryDetailSession,
  expanded: Boolean,
  padding: PaddingValues,
  modifier: Modifier = Modifier,
) {
  val grid = rememberLazyGridState()
  val currentPreviews by
    rememberUpdatedState((content.state as? DetailState.Loaded)?.page?.previews.orEmpty())
  LaunchedEffect(grid, session) {
    val shown = HashSet<Int>()
    snapshotFlow {
      grid.layoutInfo.visibleItemsInfo
        .asSequence()
        .filter { it.contentType == "preview" }
        .mapNotNull { it.key as? Int }
        .toList()
    }
      .distinctUntilChanged()
      .collect { visiblePositions ->
        val previews = currentPreviews
        if (visiblePositions.isEmpty() || previews.isEmpty()) return@collect
        for (pos in visiblePositions) {
          if (shown.add(pos)) session.previewShown(pos)
        }
        val lastPos = visiblePositions.last()
        val lastIndex = previews.indexOfFirst { it.position == lastPos }
        if (lastIndex >= 0) session.prefetch(lastIndex)
      }
  }
  FastScrollLazyVerticalGrid(
    columns = GridCells.Fixed(content.previewColumns.toInt()),
    modifier = modifier.fillMaxSize(),
    state = grid,
    contentPadding = padding,
    verticalArrangement = Arrangement.spacedBy(8.dp),
    horizontalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    full("header") { Header(content, session, expanded, Modifier.padding(top = Section)) }
    if (!expanded)
      full("buttons") { Buttons(content, session, Modifier.padding(top = Section + 4.dp)) }
    when (val state = content.state) {
      DetailState.Loading ->
        full("loading") {
          Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
            CircularWavyProgressIndicator(Modifier.testTag(DETAIL_LOADING_TAG))
          }
        }
      is DetailState.Failed ->
        full("error") {
          Box(
            Modifier.fillMaxWidth()
              .height(280.dp)
              .clickable(onClick = session::retry)
              .testTag(DETAIL_ERROR_TAG)
          ) {
            ErrorTip(state.message)
          }
        }
      is DetailState.Loaded -> loaded(state.page, session, expanded)
    }
  }
}

private fun LazyGridScope.full(key: String, content: @Composable () -> Unit) =
  item(key = key, contentType = key, span = { GridItemSpan(maxLineSpan) }) { content() }

private fun LazyGridScope.loaded(
  page: DetailPage,
  session: GalleryDetailSession,
  expanded: Boolean,
) {
  if (page.newerVersions.isNotEmpty())
    full("newer") { NewerVersions(page, session, Modifier.padding(top = Section)) }
  full("actions") {
    ActionRow(page, session, Modifier.padding(top = if (expanded) Section else 12.dp))
  }
  full("rating") { Rating(page, session, Modifier.padding(top = 8.dp)) }
  full("tags") { Tags(page, session, Modifier.padding(top = 12.dp)) }
  page.comments?.let { comments ->
    full("comments") {
      Column(
        Modifier.padding(top = Section, bottom = Section).testTag(DETAIL_COMMENTS_TAG),
        verticalArrangement = Arrangement.spacedBy(8.dp),
      ) {
        for (card in comments.comments) {
          CommentCardView(
            card,
            onClick = session::comments,
            onAuthor = session::comments,
            onLink = session::commentLink,
            maxLines = PREVIEW_COMMENT_LINES,
          )
        }
        Text(
          comments.footer,
          Modifier.fillMaxWidth()
            .clickable(onClick = session::comments)
            .testTag(DETAIL_COMMENTS_FOOTER_TAG),
          textAlign = TextAlign.Center,
          style = MaterialTheme.typography.bodyLarge,
        )
      }
    }
  }
  previews(page, session)
}

/** The card with the cover and the facts, and where the window is wide the buttons beside it. */
@Composable
private fun Header(
  content: DetailContent,
  session: GalleryDetailSession,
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
          content.info?.let { Facts(it, onClick = session::info) }
          AssistChip(
            onClick = session::category,
            label = { Text(content.category.label) },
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
            Box {
              AssistChip(
                onClick = session::uploader,
                label = { Text(content.uploader) },
                modifier = Modifier.testTag(DETAIL_UPLOADER_TAG),
                leadingIcon = {
                  Icon(
                    EhIcons.NoAccounts,
                    contentDescription = null,
                    modifier =
                      Modifier.clickable(onClick = session::blockUploader)
                        .testTag(DETAIL_BLOCK_UPLOADER_TAG),
                    tint = MaterialTheme.colorScheme.primary,
                  )
                },
              )
            }
          }
        }
      }
    }
    if (expanded) {
      Column(Modifier.width(ButtonsWidth), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Buttons(content, session, tall = true)
      }
    }
  }
}

/** The language, size, favorite count, page count and time of posting; a tap opens the details. */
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

/** The read and download buttons. */
@Composable
private fun Buttons(
  content: DetailContent,
  session: GalleryDetailSession,
  modifier: Modifier = Modifier,
  tall: Boolean = false,
) {
  val height = if (tall) 56.dp else 40.dp
  val layout = Modifier.height(height)
  if (tall) {
    Button(
      onClick = session::read,
      modifier = layout.fillMaxWidth().testTag(DETAIL_READ_TAG),
    ) {
      Text(content.readText)
    }
    FilledTonalButton(
      onClick = session::download,
      modifier = layout.fillMaxWidth().testTag(DETAIL_DOWNLOAD_TAG),
    ) {
      Text(content.downloadText)
    }
  } else {
    Row(
      modifier.fillMaxWidth().padding(horizontal = 4.dp),
      horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
      FilledTonalButton(
        onClick = session::download,
        modifier = layout.weight(1f).testTag(DETAIL_DOWNLOAD_TAG),
      ) {
        Text(content.downloadText)
      }
      Button(
        onClick = session::read,
        modifier = layout.weight(1f).testTag(DETAIL_READ_TAG),
      ) {
        Text(content.readText)
      }
    }
  }
}

@Composable
private fun NewerVersions(
  page: DetailPage,
  session: GalleryDetailSession,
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
        session.newerVersion(index)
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
private fun ActionRow(
  page: DetailPage,
  session: GalleryDetailSession,
  modifier: Modifier = Modifier,
) {
  Row(
    modifier.fillMaxWidth(),
    horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
  ) {
    ActionColumn(page.favoriteText) {
      FilledTonalIconToggleButton(
        checked = page.favorited,
        onCheckedChange = { session.favorite() },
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
      Round(Icons.Default.Search, DETAIL_SIMILAR_TAG, session::similar)
    }
    ActionColumn(page.archiveText) {
      Round(EhIcons.FolderZip, DETAIL_ARCHIVE_TAG, session::archives)
    }
    ActionColumn(page.torrentText) { Round(EhIcons.Magnet, DETAIL_TORRENT_TAG, session::torrents) }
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

@Composable
private fun Rating(page: DetailPage, session: GalleryDetailSession, modifier: Modifier = Modifier) {
  Column(
    modifier
      .fillMaxWidth()
      .clickable(onClick = session::rate)
      .padding(vertical = 8.dp)
      .testTag(DETAIL_RATING_TAG),
    horizontalAlignment = Alignment.CenterHorizontally,
    verticalArrangement = Arrangement.spacedBy(16.dp),
  ) {
    DetailRating(page.rating)
    Text(page.ratingText, style = MaterialTheme.typography.bodyLarge)
  }
}

/** The tags of the groups, each group on its own rows after the name of its namespace. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Tags(page: DetailPage, session: GalleryDetailSession, modifier: Modifier = Modifier) {
  if (page.tags.isEmpty()) {
    Text(
      page.noTagsText,
      modifier.fillMaxWidth().padding(8.dp),
      textAlign = TextAlign.Center,
      style = MaterialTheme.typography.bodyLarge,
    )
    return
  }
  Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
    for (group in page.tags) {
      Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TagChip(
          group.namespace_,
          MaterialTheme.colorScheme.primaryContainer,
          MaterialTheme.colorScheme.onPrimaryContainer,
        )
        FlowRow(
          horizontalArrangement = Arrangement.spacedBy(8.dp),
          verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
          for (tag in group.tags) TagItem(tag, session)
        }
      }
    }
  }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TagItem(tag: DetailTag, session: GalleryDetailSession) {
  var menu by remember { mutableStateOf(false) }
  Box {
    val content = MaterialTheme.colorScheme.onTertiaryContainer
    TagChip(
      tag.text,
      MaterialTheme.colorScheme.tertiaryContainer,
      if (tag.weak) content.copy(alpha = 0.5f) else content,
      Modifier.combinedClickable(
          onClick = { session.tagTapped(tag.value) },
          onLongClick = { menu = true },
        )
        .testTag(detailTagTag(tag.value)),
      underline = tag.solid,
    )
    tag.vote?.let { vote ->
      Text(
        vote,
        Modifier.align(Alignment.TopEnd).padding(horizontal = 2.dp),
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.labelSmallEmphasized.copy(fontSize = 10.sp),
      )
    }
    if (menu) {
      TagMenu(tag.value, session, onDismiss = { menu = false })
    }
  }
}

@Composable
private fun TagMenu(tag: String, session: GalleryDetailSession, onDismiss: () -> Unit) {
  val rows = remember(tag) { session.tagMenu(tag) }
  SelectItemDialog(
    rows = rows.map { it.label },
    onDismissRequest = onDismiss,
    onPick = { index ->
      onDismiss()
      session.pickTagAction(tag, rows[index].action)
    },
    rowTag = { tagActionTag(rows[it].action.name) },
  )
}

@Composable
private fun TagChip(
  text: String,
  container: Color,
  content: Color,
  modifier: Modifier = Modifier,
  underline: Boolean = false,
) {
  Text(
    text,
    modifier =
      modifier.clip(CircleShape).background(container).padding(horizontal = 12.dp, vertical = 4.dp),
    color = content,
    textDecoration = if (underline) TextDecoration.Underline else null,
    style = MaterialTheme.typography.labelLarge,
  )
}

private fun LazyGridScope.previews(page: DetailPage, session: GalleryDetailSession) {
  items(page.previews.size, key = { page.previews[it].position }, contentType = { "preview" }) {
    index ->
    val cell = page.previews[index]
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
      val clip = cell.image?.clip
      val ratio = if (clip != null) clip.width.toFloat() / clip.height else DEFAULT_THUMB_RATIO
      val key = cell.image
      var attempt by remember(key?.url) { mutableIntStateOf(0) }
      val loaded = key?.let { rememberPreview(it, attempt).value }
      Box(
        Modifier.fillMaxWidth()
          .aspectRatio(ratio)
          .clip(RoundedCornerShape(12.dp))
          .background(MaterialTheme.colorScheme.surfaceVariant)
          .combinedClickable(
            onClick = { session.openPreview(cell.position) },
            onLongClick = { if (loaded == ThumbnailState.Failed) attempt++ },
          )
          .testTag(previewTag(cell.position))
      ) {
        if (key != null && loaded != null) PreviewImage(key, loaded, Modifier.fillMaxSize())
      }
      Text(
        (cell.position + 1).toString(),
        Modifier.padding(top = 4.dp),
        style = MaterialTheme.typography.labelMedium,
      )
    }
  }
  when (val state = page.previewsState) {
    PreviewState.Idle -> Unit
    PreviewState.Loading ->
      full("previews-loading") {
        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
          CircularWavyProgressIndicator()
        }
      }
    is PreviewState.Failed ->
      full("previews-failed") {
        Box(
          Modifier.fillMaxWidth().padding(16.dp).testTag(PREVIEWS_FAILED_TAG),
          contentAlignment = Alignment.Center,
        ) {
          Text(
            state.message,
            Modifier.clickable(onClick = session::retryPreviews),
            style = MaterialTheme.typography.bodyLarge,
          )
        }
      }
  }
}
