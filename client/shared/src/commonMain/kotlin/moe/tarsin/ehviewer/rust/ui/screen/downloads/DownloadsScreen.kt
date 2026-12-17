package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.animation.Crossfade
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.CheckedItem
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.EmptyState
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GridInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.ITEM_HEIGHT_FACTOR
import moe.tarsin.ehviewer.rust.ui.component.gallery.MarginVertical
import moe.tarsin.ehviewer.rust.ui.component.gallery.MinimumItemHeight
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MAX
import moe.tarsin.ehviewer.rust.ui.component.gallery.RATIO_MIN
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.FollowSearchText
import moe.tarsin.ehviewer.rust.ui.component.search.SearchBarScreen
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.screen.list.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.DownloadsBody
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.ListLayout

/** The test tag of the list of cards or of covers. */
const val DOWNLOADS_LIST_TAG = "downloads-list"

/** The test tag of the search bar's button that switches between the cards and the grid. */
const val DOWNLOADS_GRID_TAG = "downloads-grid"

/** The test tag of the search bar's menu button. */
const val DOWNLOADS_MENU_TAG = "downloads-menu"

/** The test tag of the menu item at [index]. */
fun downloadsMenuTag(index: Int): String = "downloads-menu-$index"

/** The test tag of the spinner shown while the download list is prepared. */
const val DOWNLOADS_SPINNER_TAG = "downloads-spinner"

private val ListInterval = 4.dp

private fun DownloadsFabAction.icon(): ImageVector =
  when (this) {
    DownloadsFabAction.SHUFFLE -> EhIcons.Shuffle
    DownloadsFabAction.SORT -> EhIcons.Sort
    DownloadsFabAction.FILTER -> EhIcons.FilterList
    DownloadsFabAction.SELECT_ALL -> EhIcons.DoneAll
    DownloadsFabAction.START -> Icons.Default.PlayArrow
    DownloadsFabAction.STOP -> EhIcons.Pause
    DownloadsFabAction.DELETE -> Icons.Default.Delete
    DownloadsFabAction.MOVE -> EhIcons.DriveFileMove
  }

private fun DownloadsCard.grid() =
  GalleryCardData(
    title = title,
    uploader = uploader,
    uploaderDisowned = disowned,
    rating = rating,
    favorite = favorite,
    pages = badgePages,
    badge = badge,
  )

/**
 * The downloads of an entry: the search bar over the cards or the grid of covers with the action
 * buttons, the side sheet of the labels and the dialogs. The state is the [surface]'s snapshot;
 * [onMenu] opens the drawer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun DownloadsScreen(
  surface: DownloadsSurface,
  labels: DialogLabels,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val snapshot by surface.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fab.hidden, surface::setFabHidden)
  val hideFab = delayedFabHidden(state.fab.hidden, state.selecting)
  val margin = listMarginHorizontal()
  val field = rememberTextFieldState()
  FollowSearchText(field, state.bar.text, surface::searchText)
  val offset = rememberSearchBarOffset()
  Box(modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().animatedBlur(sheetOpen)) {
      SearchBarScreen(
        state = field,
        title = state.title,
        hint = state.searchHint,
        expanded = state.bar.expanded,
        onExpandedChange = surface::setSearchExpanded,
        onSearch = surface::submitSearch,
        onMenu = onMenu,
        suggestions = state.bar.suggestions.shown(),
        onSuggestion = surface::tapSuggestion,
        onDeleteSuggestion = surface::deleteSuggestion,
        onImageSearch = surface::openImageSearch,
        modifier = Modifier.fillMaxSize(),
        offset = offset,
        trailing = { BarActions(state, surface) { sheetOpen = true } },
      ) { barPadding ->
        Cards(
          state,
          surface,
          PaddingValues(
            start = margin + navigation.calculateStartPadding(direction),
            top = barPadding.calculateTopPadding() + MarginVertical,
            end = margin + navigation.calculateEndPadding(direction),
            bottom = navigation.calculateBottomPadding() + MarginVertical,
          ),
        )
      }
      FabLayout(
        icons = state.fab.actions.map { it.icon() },
        expanded = state.fab.expanded,
        hidden = hideFab,
        onExpandedChange = surface::setFabExpanded,
        onClick = { surface.fab(state.fab.actions[it]) },
        modifier = Modifier.align(Alignment.BottomEnd).padding(navigation).snackbarPadding(),
        closesOnTapOutside = !state.selecting,
      )
    }
    GroupSheet(state.sheet, sheetOpen, { sheetOpen = false }, surface)
    NoticeEffect(state.notice, surface::dismissNotice)
  }
  state.dialog?.let { DownloadsDialogs(it, surface, labels) }
}

/** The buttons that end the collapsed search bar: the grid switch and the menu. */
@Composable
private fun BarActions(state: DownloadsSnapshot, surface: DownloadsSurface, openSheet: () -> Unit) {
  var menu by remember { mutableStateOf(false) }
  IconButton(
    onClick = surface::toggleGrid,
    modifier = Modifier.testTag(DOWNLOADS_GRID_TAG),
    shapes = IconButtonDefaults.shapes(),
  ) {
    Icon(
      if (state.layout.grid) EhIcons.ViewList else EhIcons.GridView,
      contentDescription = null,
    )
  }
  Box {
    IconButton(
      onClick = { menu = !menu },
      modifier = Modifier.testTag(DOWNLOADS_MENU_TAG),
      shapes = IconButtonDefaults.shapes(),
    ) {
      Icon(Icons.Default.MoreVert, contentDescription = null)
    }
    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
      val items =
        listOf<Pair<String, () -> Unit>>(
          state.menu.labels to openSheet,
          state.menu.startAll to surface::startAll,
          state.menu.stopAll to surface::stopAll,
          state.menu.resetProgress to surface::resetProgress,
          state.menu.startAllReversed to surface::startAllReversed,
        )
      items.forEachIndexed { index, (text, action) ->
        DropdownMenuItem(
          text = { androidx.compose.material3.Text(text) },
          onClick = {
            menu = false
            action()
          },
          modifier = Modifier.testTag(downloadsMenuTag(index)),
        )
      }
    }
  }
}

/** The body: the cards or the covers, the spinner while the list is prepared or the empty tip. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Cards(state: DownloadsSnapshot, surface: DownloadsSurface, padding: PaddingValues) {
  Crossfade(targetState = state.layout.grid, label = "Downloads") { grid ->
    if (grid) {
      CoverGrid(state, surface, padding)
    } else {
      CardColumn(state, surface, padding)
    }
  }
  when (val body = state.body) {
    DownloadsBody.Restoring ->
      Box(
        Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface),
        contentAlignment = Alignment.Center,
      ) {
        CircularWavyProgressIndicator(Modifier.testTag(DOWNLOADS_SPINNER_TAG))
      }
    is DownloadsBody.Empty ->
      EmptyState(body.message, Modifier.padding(padding), icon = EhIcons.Download)
    DownloadsBody.Cards -> Unit
  }
}

/** The height of a card: nine times the thumbnail size setting, at least 120 dp. */
@Composable
private fun cardHeight(layout: ListLayout): Dp =
  with(LocalDensity.current) {
    (layout.thumbSize.toInt().toDp() * ITEM_HEIGHT_FACTOR).coerceAtLeast(MinimumItemHeight)
  }

@Composable
private fun CardColumn(
  state: DownloadsSnapshot,
  surface: DownloadsSurface,
  padding: PaddingValues,
) {
  val height = cardHeight(state.layout)
  FastScrollLazyColumn(
    modifier = Modifier.fillMaxSize(),
    listModifier = Modifier.testTag(DOWNLOADS_LIST_TAG),
    contentPadding = padding,
    verticalArrangement = Arrangement.spacedBy(ListInterval),
  ) {
    items(state.cards, key = { it.gid }, contentType = { "card" }) { card ->
      CheckedItem(
        checked = card.checked,
        modifier = itemAnimation(),
        markModifier = Modifier.testTag(downloadCheckTag(card.gid)),
      ) { source ->
        DownloadCard(
          card = card,
          selecting = state.selecting,
          interactionSource = source,
          onClick = { surface.tap(card.gid) },
          onLongClick = { surface.longPress(card.gid) },
          onCover = { surface.openDetail(card.gid) },
          onButton = {
            if (card.button == uniffi.ehviewer.DownloadsButton.STOP) surface.stop(card.gid)
            else if (card.button == uniffi.ehviewer.DownloadsButton.START) surface.start(card.gid)
          },
          modifier = Modifier.height(height).testTag(downloadTag(card.gid)),
        ) { cover ->
          ThumbnailImage(card.thumbnail, cover)
        }
      }
    }
  }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun CoverGrid(state: DownloadsSnapshot, surface: DownloadsSurface, padding: PaddingValues) {
  val loader = LocalThumbnailLoader.current
  val ratios = remember { HashMap<Long, Float>() }
  FastScrollLazyVerticalStaggeredGrid(
    columns = StaggeredGridCells.Fixed(state.layout.thumbColumns.toInt()),
    listModifier = Modifier.testTag(DOWNLOADS_LIST_TAG),
    modifier = Modifier.fillMaxSize(),
    contentPadding = padding,
    verticalItemSpacing = GridInterval,
    horizontalArrangement = Arrangement.spacedBy(GridInterval),
  ) {
    items(state.cards, key = { it.gid }, contentType = { "cover" }) { card ->
      var ratio by
        remember(card.gid) {
          mutableFloatStateOf(
            ratios[card.gid]
              ?: loader.cached(card.thumbnail)?.let {
                (it.width.toFloat() / it.height).coerceIn(RATIO_MIN, RATIO_MAX)
              }
              ?: DEFAULT_THUMB_RATIO
          )
        }
      GalleryGridItem(
        data = card.grid(),
        onClick = { surface.tap(card.gid) },
        onLongClick = { surface.openDetail(card.gid) },
        modifier = itemAnimation().testTag(downloadTag(card.gid)),
      ) {
        ThumbnailImage(
          card.thumbnail,
          Modifier.fillMaxWidth().aspectRatio(ratio),
          onLoaded = {
            val loadedRatio = (it.width.toFloat() / it.height).coerceIn(RATIO_MIN, RATIO_MAX)
            ratios[card.gid] = loadedRatio
            ratio = loadedRatio
          },
        )
      }
    }
  }
}
