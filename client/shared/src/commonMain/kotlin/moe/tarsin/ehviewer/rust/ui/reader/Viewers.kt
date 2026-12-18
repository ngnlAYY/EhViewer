package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.delay
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts
import uniffi.ehviewer.ReadingSnapshot

/** The most a page of a pager zooms, as a factor of the size it fits at. */
internal const val PAGER_MAX_ZOOM = 5f

/** The most a column of webtoon pages zooms. */
internal const val WEBTOON_MAX_ZOOM = 3f

/** How far a tap or key scrolls a continuous reader, as a fraction of its height. */
internal const val SCROLL_FRACTION = 0.75f

/** The gap between the pages of the continuous vertical mode. */
private val PAGE_GAP = 15.dp

/** The zoom state cache for pages of the pager, by page index. */
internal typealias PageZooms = ZoomCache

/** The factor that scales a page of [source] pixels to the viewer's [target] for the scale type. */
fun scaleFactor(type: Int, source: Size, target: Size): Float {
  val fit = min(target.width / source.width, target.height / source.height)
  return when (type) {
    2 -> max(target.width / source.width, target.height / source.height)
    3 -> target.width / source.width
    4 -> target.height / source.height
    5 -> 1f
    6 ->
      if (source.width > source.height) target.height / source.height
      else target.width / source.width
    else -> fit
  }
}

/** The side a zoomed page starts at: 1 aligns left, 0 centers, -1 aligns right. */
fun zoomStartAlignment(value: Int, rtl: Boolean, vertical: Boolean): Float =
  when (value) {
    1 -> if (vertical) 0f else if (rtl) -1f else 1f
    2 -> 1f
    3 -> -1f
    else -> 0f
  }

/**
 * The pager: one page at a time, turned by a drag, the mouse wheel or the viewer's moves. Each page
 * zooms and pans on its own, a tap goes to Rust with how far the page can still pan, a long tap
 * opens the page's actions when [longTap] is set, and a double tap zooms as Rust decides.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun PagerViewer(
  session: ReaderSession,
  reading: ReadingSnapshot,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  pagerState: PagerState,
  zooms: PageZooms,
  modifier: Modifier = Modifier,
) {
  val rtl = reading.mode == ReaderMode.RIGHT_TO_LEFT
  val vertical = reading.mode == ReaderMode.VERTICAL
  val systemRtl = LocalLayoutDirection.current == LayoutDirection.Rtl
  val layout = remember(rtl, vertical, systemRtl) { session.pagerLayout(rtl, systemRtl, vertical) }
  val pages = reading.pages
  val content: @Composable (Int) -> Unit = { index ->
    PagerPage(session, pages[index], layout.rtl, vertical, settings, texts, zooms)
  }
  val wheel = modifier.pointerInput(session) { turnOnWheel(session) }
  if (vertical) {
    VerticalPager(
      state = pagerState,
      modifier = wheel,
      beyondViewportPageCount = 1,
      key = { it },
      pageContent = { content(it) },
    )
  } else {
    HorizontalPager(
      state = pagerState,
      modifier = wheel,
      beyondViewportPageCount = 1,
      reverseLayout = layout.reverseLayout,
      key = { it },
      pageContent = { content(it) },
    )
  }
}

/** Sends each turn of the mouse wheel to Rust before the pager can scroll with it. */
private suspend fun PointerInputScope.turnOnWheel(session: ReaderSession) {
  awaitPointerEventScope {
    while (true) {
      val event = awaitPointerEvent(PointerEventPass.Initial)
      if (event.type != PointerEventType.Scroll) continue
      val delta = event.changes.fold(0f) { sum, change -> sum + change.scrollDelta.y }
      if (delta != 0f) {
        event.changes.forEach { it.consume() }
        session.wheel(delta > 0f)
      }
    }
  }
}

@Composable
private fun PagerPage(
  session: ReaderSession,
  page: ReaderPage,
  rtl: Boolean,
  vertical: Boolean,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  zooms: PageZooms,
) {
  val index = page.index.toInt()
  val zoom = remember(zooms, index) { zooms.getOrPut(index) { ZoomState(PAGER_MAX_ZOOM) } }
  val current = rememberUpdatedState(settings)
  val filter = remember(settings.grayScale, settings.invertedColors) { pageColorFilter(settings) }
  val density = LocalDensity.current
  Box(
    Modifier.fillMaxSize()
      .clipToBounds()
      .onSizeChanged { zoom.resize(it.toSize()) }
      .pointerInput(zoom, vertical) {
        detectZoomGestures(zoom, if (vertical) PagerAxis.Vertical else PagerAxis.Horizontal)
      }
      .pointerInput(zoom, index) {
        detectTapGestures(
          onTap = { position ->
            val size = zoom.viewport
            if (size != Size.Zero) {
              session.tap(
                position.x / size.width,
                position.y / size.height,
                zoom.remainingLeft,
                zoom.remainingRight,
              )
            }
          },
          onDoubleTap = { position ->
            when (session.doubleTap(zoom.fraction)) {
              ReaderDoubleTap.IGNORE -> Unit
              ReaderDoubleTap.RESET_ZOOM -> zoom.reset()
              ReaderDoubleTap.ZOOM_IN ->
                zoom.zoomTo(
                  2f,
                  position - Offset(zoom.viewport.width / 2f, zoom.viewport.height / 2f),
                )
            }
          },
          onLongPress = { if (current.value.longTapAction) session.pagePressed(index) },
        )
      },
    contentAlignment = Alignment.Center,
  ) {
    PageItem(session, page, texts, placeholder = { Modifier.fillMaxSize() }) { bitmap ->
      val viewport = zoom.viewport
      if (viewport != Size.Zero) {
        val source = Size(bitmap.width.toFloat(), bitmap.height.toFloat())
        val factor = scaleFactor(settings.imageScaleType, source, viewport)
        val content = Size(source.width * factor, source.height * factor)
        val horizontal = zoomStartAlignment(settings.zoomStart, rtl, vertical)
        LaunchedEffect(content, horizontal) { zoom.place(content, horizontal, 1f) }
        LaunchedEffect(bitmap, settings.landscapeZoom, settings.imageScaleType) {
          val fit = scaleFactor(1, source, viewport)
          if (
            settings.landscapeZoom && settings.imageScaleType == 1 && source.width > source.height
          ) {
            delay(LANDSCAPE_ZOOM_DELAY)
            if (zoom.scale == 1f) {
              val target = scaleFactor(4, source, viewport) / fit
              zoom.zoomTo(
                target.coerceAtMost(PAGER_MAX_ZOOM),
                Offset(-horizontal * viewport.width / 2f, 0f),
              )
            }
          }
        }
        Canvas(
          Modifier.testTag(pageTag(index))
            .requiredSize(
              with(density) { content.width.toDp() },
              with(density) { content.height.toDp() },
            )
            .graphicsLayer {
              scaleX = zoom.scale
              scaleY = zoom.scale
              translationX = zoom.offset.x
              translationY = zoom.offset.y
            }
        ) {
          with(bitmap) { draw(filter) }
        }
      }
    }
  }
}

/** The test tag of the drawn pixels of page [index]; it exists once the page is decoded. */
fun pageTag(index: Int): String = "reader-page-$index"

/** How long a wide page rests at its fit before it zooms to fill the height. */
private const val LANDSCAPE_ZOOM_DELAY = 500L

/**
 * The continuous column of pages: each page fills the width (less the side padding), the whole
 * column zooms and pans sideways, and a drag along the column scrolls it.
 */
@Composable
internal fun WebtoonViewer(
  session: ReaderSession,
  reading: ReadingSnapshot,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  listState: LazyListState,
  zoom: ZoomState,
  modifier: Modifier = Modifier,
) {
  val density = LocalDensity.current
  val filter = remember(settings.grayScale, settings.invertedColors) { pageColorFilter(settings) }
  val gaps = reading.mode == ReaderMode.CONTINUOUS_VERTICAL
  val width = zoom.viewport.width
  val padding = with(density) { (width * settings.webtoonSidePadding / 100f).toDp() }
  val current = rememberUpdatedState(reading)
  val longTap = rememberUpdatedState(settings.longTapAction)
  val edgePan =
    remember(zoom) {
      object : NestedScrollConnection {
        override fun onPostScroll(
          consumed: Offset,
          available: Offset,
          source: NestedScrollSource,
        ): Offset {
          if (zoom.scale <= 1f || available.y == 0f) return Offset.Zero
          val before = zoom.offset.y
          zoom.panBy(Offset(0f, available.y * zoom.scale))
          return Offset(0f, (zoom.offset.y - before) / zoom.scale)
        }
      }
    }
  Box(
    modifier
      .clipToBounds()
      .nestedScroll(edgePan)
      .onSizeChanged {
        zoom.resize(it.toSize())
        zoom.place(it.toSize(), 0f, 0f)
      }
      .pointerInput(zoom) { detectZoomGestures(zoom, PagerAxis.Vertical) }
      .pointerInput(zoom) {
        detectTapGestures(
          onTap = { position ->
            val size = zoom.viewport
            if (size != Size.Zero) {
              session.tap(position.x / size.width, position.y / size.height, null, null)
            }
          },
          onDoubleTap = { position ->
            when (session.doubleTap(zoom.fraction)) {
              ReaderDoubleTap.IGNORE -> Unit
              ReaderDoubleTap.RESET_ZOOM -> zoom.reset()
              ReaderDoubleTap.ZOOM_IN ->
                zoom.zoomTo(
                  2f,
                  position - Offset(zoom.viewport.width / 2f, zoom.viewport.height / 2f),
                )
            }
          },
          onLongPress = { position ->
            if (longTap.value) {
              val y =
                (position.y - zoom.offset.y - zoom.viewport.height / 2f) / zoom.scale +
                  zoom.viewport.height / 2f
              val hit =
                listState.layoutInfo.visibleItemsInfo.find {
                  it.offset <= y && it.offset + it.size > y
                }
              if (hit != null) session.pagePressed(current.value.pages[hit.index].index.toInt())
            }
          },
        )
      }
  ) {
    LazyColumn(
      modifier =
        Modifier.fillMaxSize().graphicsLayer {
          scaleX = zoom.scale
          scaleY = zoom.scale
          translationX = zoom.offset.x
          translationY = zoom.offset.y
        },
      state = listState,
      contentPadding = PaddingValues(horizontal = padding),
      verticalArrangement = Arrangement.spacedBy(if (gaps) PAGE_GAP else 0.dp),
    ) {
      items(reading.pages, key = { it.index.toInt() }, contentType = { "page" }) { page ->
        PageItem(session, page, texts) { bitmap ->
          Canvas(
            Modifier.fillMaxWidth()
              .aspectRatio(bitmap.width.toFloat() / bitmap.height)
              .testTag(pageTag(page.index.toInt()))
          ) {
            with(bitmap) { draw(filter) }
          }
        }
      }
    }
  }
}
