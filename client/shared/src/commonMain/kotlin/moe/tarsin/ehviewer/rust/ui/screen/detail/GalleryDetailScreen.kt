package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AppBarRow
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.LocalSnackbarOffer
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.ProvideAssistContent
import moe.tarsin.ehviewer.rust.ui.component.BusyDialog
import moe.tarsin.ehviewer.rust.ui.component.EhCollapsingTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.gallery.ActionSheetDialog
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.GalleryDetailScreenInterface

/** The test tag of the gallery detail screen's error before the page exists. */
const val DETAIL_FAILED_TAG = "detail-failed"

/** The test tag of the more actions button of the toolbar. */
const val DETAIL_MORE_TAG = "detail-more"

/** The test tag of the indicator of the progress dialog. */
const val DETAIL_BUSY_TAG = "detail-busy"

/** The window width from which the page uses the wide layout. */
private val ExpandedWidth = 840.dp

/** The smaller side of the window from which the content keeps the wide margin. */
private val WideSide = 600.dp

/**
 * The detail page of a gallery. It loads on its own: a spinner, the error a tap asks again, then
 * the header, the actions, the rating, the tags, the comments and the previews. The toolbar holds
 * the share, add tag and refresh actions and the others in its overflow menu; the dialogs and the
 * offer to continue reading come from the snapshot, as does the progress dialog of a step the page
 * waits for. The questions of the download and favorite buttons are answered through [actions].
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GalleryDetailScreen(
  view: EntryView<GalleryDetailScreenInterface, DetailSnapshot>,
  actions: EntryActionsInterface,
  labels: DialogLabels,
  onBack: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val screen = view.handle
  val state = view.shown() ?: return
  val density = LocalDensity.current
  val window = LocalWindowInfo.current.containerSize
  val (windowWidth, windowHeight) = with(density) { window.width.toDp() to window.height.toDp() }
  val expanded = windowWidth >= ExpandedWidth
  val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
  val offerSnackbar = LocalSnackbarOffer.current
  NoticeEffect(state.notice, screen::dismissNotice)
  NoticeEffect(state.actions.notice, actions::dismissNotice)
  val offer = state.readOffer
  LaunchedEffect(offer) {
    if (offer != null) {
      screen.readFromAnswered(offerSnackbar(offer.message, offer.action))
    }
  }
  if (state.webUrl.isNotEmpty()) ProvideAssistContent(state.webUrl)
  Scaffold(
    modifier = modifier.fillMaxSize().nestedScroll(scroll.nestedScrollConnection),
    topBar = {
      EhCollapsingTopAppBar(
        title = state.title,
        scrollBehavior = scroll,
        onBack = onBack,
        actions = {
          AppBarRow(
            overflowIndicator = {
              IconButton(
                onClick = { it.show() },
                modifier = Modifier.testTag(DETAIL_MORE_TAG),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(Icons.Default.MoreVert, contentDescription = null)
              }
            },
            maxItemCount = if (expanded) 4 else 2,
          ) {
            clickableItem(
              onClick = screen::share,
              icon = { Icon(Icons.Default.Share, contentDescription = state.labels.share) },
              label = state.labels.share,
            )
            clickableItem(
              onClick = screen::addTag,
              icon = { Icon(EhIcons.NewLabel, contentDescription = state.labels.addTag) },
              label = state.labels.addTag,
            )
            clickableItem(
              onClick = screen::refresh,
              icon = { Icon(Icons.Default.Refresh, contentDescription = state.labels.refresh) },
              label = state.labels.refresh,
            )
            clickableItem(
              onClick = screen::clearCache,
              icon = {},
              label = state.labels.clearCache,
            )
            clickableItem(
              onClick = screen::openBrowser,
              icon = {},
              label = state.labels.openInBrowser,
            )
            clickableItem(
              onClick = screen::exportArchive,
              icon = {},
              label = state.labels.exportArchive,
            )
          }
        },
      )
    },
  ) { inner ->
    val direction = LocalLayoutDirection.current
    val navigation = WindowInsets.navigationBars.asPaddingValues()
    val gap = if (minOf(windowWidth, windowHeight) >= WideSide) 24.dp else 16.dp
    val padding =
      PaddingValues(
        start = gap + inner.calculateStartPadding(direction),
        top = inner.calculateTopPadding(),
        end = gap + inner.calculateEndPadding(direction),
        bottom = inner.calculateBottomPadding() + navigation.calculateBottomPadding() + gap,
      )
    when (val body = state.body) {
      DetailBody.Loading ->
        Box(Modifier.fillMaxSize().padding(inner), contentAlignment = Alignment.Center) {
          CircularWavyProgressIndicator()
        }
      is DetailBody.Failed ->
        Box(Modifier.fillMaxSize().padding(inner).testTag(DETAIL_FAILED_TAG)) {
          Box(Modifier.fillMaxSize().clickable(onClick = screen::retry)) {
            ErrorTip(body.message)
          }
        }
      is DetailBody.Content -> GalleryDetailContent(body.content, screen, expanded, padding)
    }
  }
  state.dialog?.let { GalleryDetailDialogs(it, screen, labels) }
  state.busy?.let { BusyDialog(it, DETAIL_BUSY_TAG) }
  state.actions.sheet?.let { ActionSheetDialog(it, actions, labels) }
}
