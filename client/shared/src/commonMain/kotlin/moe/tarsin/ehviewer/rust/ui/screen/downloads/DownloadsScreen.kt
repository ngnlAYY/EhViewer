package moe.tarsin.ehviewer.rust.ui.screen.downloads

import androidx.compose.animation.Crossfade
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.items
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.CheckedItem
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.EmptyState
import moe.tarsin.ehviewer.rust.ui.component.FabLayout
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyVerticalStaggeredGrid
import moe.tarsin.ehviewer.rust.ui.component.animatedBlur
import moe.tarsin.ehviewer.rust.ui.component.delayedFabHidden
import moe.tarsin.ehviewer.rust.ui.component.gallery.ActionSheetDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridThumbnail
import moe.tarsin.ehviewer.rust.ui.component.gallery.GridInterval
import moe.tarsin.ehviewer.rust.ui.component.gallery.UpdateDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.VersionCheckBar
import moe.tarsin.ehviewer.rust.ui.component.gallery.cardListPadding
import moe.tarsin.ehviewer.rust.ui.component.gallery.listItemHeight
import moe.tarsin.ehviewer.rust.ui.component.gallery.listMarginHorizontal
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.rememberFabHideConnection
import moe.tarsin.ehviewer.rust.ui.component.search.BoundSearchBar
import moe.tarsin.ehviewer.rust.ui.component.search.rememberSearchBarOffset
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailImage
import moe.tarsin.ehviewer.rust.ui.screen.list.toSuggestions
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.DownloadsBody
import uniffi.ehviewer.DownloadsButton
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.EntryUpdateInterface
import uniffi.ehviewer.ThumbnailKey

const val DOWNLOADS_LIST_TAG = "downloads-list"

const val DOWNLOADS_GRID_TAG = "downloads-grid"

const val DOWNLOADS_MENU_TAG = "downloads-menu"

fun downloadsMenuTag(index: Int): String = "downloads-menu-$index"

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
    newer = newer,
  )

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun DownloadsScreen(
  view: EntryView<DownloadsScreenInterface, DownloadsSnapshot>,
  bar: EntrySearchInterface,
  actions: EntryActionsInterface,
  update: EntryUpdateInterface,
  labels: DialogLabels,
  onMenu: () -> Unit,
) {
  val state = view.shown() ?: return
  val downloads = view.handle
  val navigation = WindowInsets.navigationBars.asPaddingValues()
  val direction = LocalLayoutDirection.current
  var sheetOpen by remember { mutableStateOf(false) }
  val hide = rememberFabHideConnection(state.fab.hidden, downloads::setFabHidden)
  val hideFab = delayedFabHidden(state.fab.hidden, state.selecting)
  val margin = listMarginHorizontal()
  val offset = rememberSearchBarOffset()
  // The height of the running check's strip, which the end of the cards scrolls above.
  var stripRoom by remember { mutableStateOf(0.dp) }
  // A list read with another filter may be too short to scroll the bar back.
  LaunchedEffect(state.searchBarResets) { offset.reset() }
  Box(Modifier.fillMaxSize().nestedScroll(hide)) {
    Box(Modifier.fillMaxSize().animatedBlur(sheetOpen)) {
      BoundSearchBar(
        bar = bar,
        text = state.bar.text,
        expanded = state.bar.expanded,
        suggestions = state.bar.suggestions.toSuggestions(),
        title = state.title,
        hint = state.searchHint,
        onMenu = onMenu,
        offset = offset,
        trailing = { BarActions(state, downloads) { sheetOpen = true } },
      ) { barPadding ->
        Cards(
          state,
          downloads,
          cardListPadding(
            barPadding,
            navigation,
            direction,
            margin,
            below = if (state.check != null) stripRoom else 0.dp,
          ),
        )
        state.check?.let {
          VersionCheckBar(it, labels.dismiss, { stripRoom = it }, downloads::cancelVersionCheck)
        }
      }
      val fab = state.fab.actions
      FabLayout(
        icons = remember(fab) { fab.map { it.icon() } },
        expanded = state.fab.expanded,
        hidden = hideFab,
        onExpandedChange = downloads::setFabExpanded,
        onClick = { downloads.fab(fab[it]) },
        modifier = Modifier.align(Alignment.BottomEnd).padding(navigation).snackbarPadding(),
        closesOnTapOutside = !state.selecting,
      )
    }
    state.sheet?.let { GroupSheet(it, sheetOpen, { sheetOpen = false }, downloads) }
    NoticeEffect(state.notice, downloads::dismissNotice)
    NoticeEffect(state.actions?.notice, actions::dismissNotice)
  }
  state.dialog?.let { DownloadsDialogs(it, downloads, bar, labels) }
  state.update?.let {
    UpdateDialog(it, labels.dismiss, update::setDelete, update::confirm, update::dismiss)
  }
  state.actions?.sheet?.let { ActionSheetDialog(it, actions, labels) }
}

@Composable
private fun BarActions(
  state: DownloadsSnapshot,
  downloads: DownloadsScreenInterface,
  openSheet: () -> Unit,
) {
  var menu by remember { mutableStateOf(false) }
  IconButton(
    onClick = downloads::toggleGrid,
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
          state.menu.startAll to downloads::startAll,
          state.menu.stopAll to downloads::stopAll,
          state.menu.resetProgress to downloads::resetProgress,
          state.menu.startAllReversed to downloads::startAllReversed,
          state.menu.checkVersions to downloads::checkVersions,
        )
      items.forEachIndexed { index, (text, action) ->
        DropdownMenuItem(
          text = { Text(text) },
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

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Cards(
  state: DownloadsSnapshot,
  downloads: DownloadsScreenInterface,
  padding: PaddingValues,
) {
  Crossfade(targetState = state.layout.grid, label = "Downloads") { grid ->
    if (grid) {
      CoverGrid(state, downloads, padding)
    } else {
      CardColumn(state, downloads, padding)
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

@Composable
private fun CardColumn(
  state: DownloadsSnapshot,
  downloads: DownloadsScreenInterface,
  padding: PaddingValues,
) {
  val height = listItemHeight(state.layout.thumbSize)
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
          onClick = { downloads.tap(card.gid) },
          onLongClick = { downloads.longPress(card.gid) },
          onCover = { downloads.openDetail(card.gid) },
          onUpdate = { downloads.openUpdate(card.gid) },
          onButton = {
            if (card.button == DownloadsButton.STOP) downloads.stop(card.gid)
            // Starting a finished download fetches the pages whose files are missing.
            else downloads.start(card.gid)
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
private fun CoverGrid(
  state: DownloadsSnapshot,
  downloads: DownloadsScreenInterface,
  padding: PaddingValues,
) {
  val shapes = remember { HashMap<ThumbnailKey, Float>() }
  FastScrollLazyVerticalStaggeredGrid(
    columns = StaggeredGridCells.Fixed(state.layout.thumbColumns.toInt()),
    listModifier = Modifier.testTag(DOWNLOADS_LIST_TAG),
    modifier = Modifier.fillMaxSize(),
    contentPadding = padding,
    verticalItemSpacing = GridInterval,
    horizontalArrangement = Arrangement.spacedBy(GridInterval),
  ) {
    items(state.cards, key = { it.gid }, contentType = { "cover" }) { card ->
      GalleryGridItem(
        data = card.grid(),
        onClick = { downloads.tap(card.gid) },
        onLongClick = { downloads.openDetail(card.gid) },
        modifier = itemAnimation().testTag(downloadTag(card.gid)),
      ) {
        GalleryGridThumbnail(card.thumbnail, ratio = 0f, shapes)
      }
    }
  }
}
