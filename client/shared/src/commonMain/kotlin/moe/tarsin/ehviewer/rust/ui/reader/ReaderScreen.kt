package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.layout.LazyLayoutCacheWindow
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.math.max
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.login.LocalApplicationLocked
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderDialog
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderKey
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts
import uniffi.ehviewer.ReadingSnapshot
import uniffi.ehviewer.ThemeSnapshot

const val READER_TAG = "reader"

const val READER_FAILURE_TAG = "reader-failure"

const val READER_OPENING_TAG = "reader-opening"

private val GrayBackground = Color(0xFF202125)

/**
 * The page background of the stored reader theme: 0 white, 2 gray, 3 gray in a dark system theme
 * and white otherwise, any other value black.
 */
@Composable
internal fun readerBackground(theme: Int): Color {
  val dark = isSystemInDarkTheme()
  return when (theme) {
    0 -> Color.White
    2 -> GrayBackground
    3 -> if (dark) GrayBackground else Color.White
    else -> Color.Black
  }
}

/**
 * The reader of a gallery or an archive. Rust decides what it shows; it draws that and reports the
 * viewer's gestures and keys. The viewer takes Rust's moves each time [ReadingSnapshot.moves]
 * changes.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ReaderScreen(
  view: EntryView<ReaderInterface, ReaderView>,
  labels: DialogLabels,
  onBack: () -> Unit,
) {
  val reader = view.handle
  val texts = remember(reader) { reader.texts() }
  val shown = view.shown() ?: return
  val current = shown.screen
  val settings = current.settings
  val background = readerBackground(settings.readerTheme)
  NoticeEffect(current.notice, reader::dismissNotice)
  val bars = (current.body as? ReaderBody.Reading)?.reading?.bars == true
  StatusBarIcons(if (bars) !isSystemInDarkTheme() else background == Color.White)
  Box(Modifier.fillMaxSize().background(background).testTag(READER_TAG)) {
    val dark = background != Color.White
    val theme =
      remember(dark) {
        DefaultThemeSnapshot.copy(darkMode = if (dark) DarkMode.DARK else DarkMode.LIGHT)
      }
    // Measured before the pages compose, which ask for themselves, so Rust knows the viewer's size
    // by then. It is told while the pages open, as Rust asks for the first one itself.
    Box(
      Modifier.fillMaxSize().windowInsetsPadding(viewerInsets(settings)).onSizeChanged {
        reader.viewport(it.width.toUInt(), it.height.toUInt())
      }
    )
    when (val body = current.body) {
      ReaderBody.Opening ->
        EhTheme(theme) {
          Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularWavyProgressIndicator(Modifier.testTag(READER_OPENING_TAG))
          }
        }
      is ReaderBody.Failed ->
        EhTheme(theme) {
          Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
              text = body.message,
              modifier = Modifier.padding(16.dp).testTag(READER_FAILURE_TAG),
              color = MaterialTheme.colorScheme.error,
              style = MaterialTheme.typography.titleLarge,
            )
          }
        }
      ReaderBody.Locked -> Unit
      is ReaderBody.Reading ->
        ReadingContent(
          reader,
          body.reading,
          shown.pages,
          settings,
          texts,
          theme,
          onBack,
        )
    }
  }
  when (val dialog = current.dialog) {
    is ReaderDialog.Password -> PasswordDialog(reader, dialog, texts, labels)
    is ReaderDialog.Page -> PageSheet(reader, dialog.index.toInt(), texts)
    is ReaderDialog.Settings -> {
      val reading = (current.body as? ReaderBody.Reading)?.reading
      val webtoon =
        reading?.mode == ReaderMode.WEBTOON || reading?.mode == ReaderMode.CONTINUOUS_VERTICAL
      SettingsSheet(reader, dialog.page, settings, texts, webtoon)
    }
    null -> Unit
  }
}

/** The insets the pages keep clear of under the settings. */
@Composable
private fun viewerInsets(settings: ReaderSettingsView): WindowInsets =
  if (settings.fullscreen) {
    if (settings.cutoutShort) WindowInsets() else WindowInsets.displayCutout
  } else {
    WindowInsets.systemBars
  }

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ReadingContent(
  reader: ReaderInterface,
  reading: ReadingSnapshot,
  pages: ReaderPages,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  theme: ThemeSnapshot,
  onBack: () -> Unit,
) {
  val count = pages.size
  val webtoon = reading.mode == ReaderMode.WEBTOON || reading.mode == ReaderMode.CONTINUOUS_VERTICAL
  val start = (reading.slider.toInt() - 1).coerceIn(0, max(0, count - 1))
  val pagerState = rememberPagerState(start) { count }
  val listState =
    rememberLazyListState(
      LazyLayoutCacheWindow(SCROLL_FRACTION, SCROLL_FRACTION),
      start,
    )
  val webZoom = remember { ZoomState(WEBTOON_MAX_ZOOM) }
  val zooms = remember { ZoomCache() }
  val sharper =
    rememberSharperPages(reader) {
      if (webtoon) columnView(listState, webZoom) else pagerView(pagerState)
    }
  val currentReading = rememberUpdatedState(reading)
  val currentSettings = rememberUpdatedState(settings)
  val currentWebtoon = rememberUpdatedState(webtoon)

  LaunchedEffect(reader) {
    snapshotFlow { currentReading.value.moves }
      .collect {
        for (move in reader.takeMoves()) {
          // A touch or a later move cancels a scroll, which must not end the collection.
          launch {
            perform(
              move,
              pages.size,
              currentSettings.value.pageTransitions,
              currentWebtoon.value,
              pagerState,
              listState,
              zooms,
            )
          }
        }
      }
  }
  LaunchedEffect(webtoon) {
    val index = (currentReading.value.slider.toInt() - 1).coerceIn(0, max(0, count - 1))
    if (webtoon) {
      listState.scrollToItem(index)
      snapshotFlow {
          with(listState.layoutInfo) {
            visibleItemsInfo
              .lastOrNull { it.offset <= max(viewportStartOffset, viewportEndOffset - it.size) }
              ?.index
          }
        }
        .filterNotNull()
        .drop(1)
        .collect { reader.pageShown(it.toUInt()) }
    } else {
      pagerState.scrollToPage(index)
      snapshotFlow { pagerState.currentPage }.drop(1).collect { reader.pageShown(it.toUInt()) }
    }
  }

  val focus = remember { FocusRequester() }
  // The application lock takes the focus; the keys are the reader's again once it lifts.
  val locked = LocalApplicationLocked.current
  LaunchedEffect(locked) { if (!locked) focus.requestFocus() }
  Box(
    Modifier.fillMaxSize()
      .onPreviewKeyEvent { event ->
        keyOf(event.key)?.let { reader.key(it, event.type == KeyEventType.KeyDown) } ?: false
      }
      .focusRequester(focus)
      .focusable()
  ) {
    EhTheme(theme) {
      // A touch on the viewer, once it ends or the scrolling takes it over, lets the pages move the
      // slider again; a touch on the bars does not.
      Box(
        Modifier.fillMaxSize()
          .pointerInput(reader) {
            awaitEachGesture {
              waitForUpOrCancellation()
              reader.touchReleased()
            }
          }
          .windowInsetsPadding(viewerInsets(settings))
      ) {
        if (webtoon) {
          WebtoonViewer(
            reader,
            reading.mode,
            pages,
            settings,
            texts,
            listState,
            webZoom,
            sharper,
            Modifier.fillMaxSize(),
          )
        } else {
          PagerViewer(
            reader,
            reading.mode,
            pages,
            settings,
            texts,
            pagerState,
            zooms,
            sharper,
            Modifier.fillMaxSize(),
          )
        }
        NavigationOverlay(reading.overlay, reading.regions, texts, Modifier.fillMaxSize())
      }
    }
    ReaderContentOverlay(reading.dimming, reading.color)
    if (reading.pageNumber) {
      PageIndicatorText(
        current = reading.slider.toInt(),
        total = count,
        modifier = Modifier.align(Alignment.BottomCenter).navigationBarsPadding(),
      )
    }
    ReaderAppBars(reader, reading, count, settings, texts, onBack = onBack)
  }
}

private suspend fun perform(
  move: ReaderMove,
  count: Int,
  animated: Boolean,
  webtoon: Boolean,
  pagerState: PagerState,
  listState: LazyListState,
  zooms: ZoomCache,
) {
  when (move) {
    is ReaderMove.To -> {
      val index = move.index.toInt().coerceIn(0, max(0, count - 1))
      if (webtoon) listState.scrollToItem(index)
      else if (animated) pagerState.animateScrollToPage(index) else pagerState.scrollToPage(index)
    }
    is ReaderMove.Scroll -> {
      val distance = listState.layoutInfo.viewportSize.height * SCROLL_FRACTION
      val delta = if (move.down) distance else -distance
      if (animated) listState.animateScrollBy(delta) else listState.scrollBy(delta)
    }
    is ReaderMove.Pan -> {
      val zoom = zooms[pagerState.currentPage] ?: return
      val distance = zoom.viewport.width
      zoom.panBy(Offset(if (move.right) -distance else distance, 0f))
    }
  }
}

private fun keyOf(key: Key): ReaderKey? =
  when (key) {
    Key.DirectionUp,
    Key.PageUp -> ReaderKey.UP
    Key.DirectionDown,
    Key.PageDown -> ReaderKey.DOWN
    Key.VolumeUp -> ReaderKey.VOLUME_UP
    Key.VolumeDown -> ReaderKey.VOLUME_DOWN
    else -> null
  }
