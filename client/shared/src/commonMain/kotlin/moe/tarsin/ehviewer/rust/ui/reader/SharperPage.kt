package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.graphics.ImageBitmap
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.IO
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import moe.tarsin.ehviewer.rust.ui.image.pixelTiles
import uniffi.ehviewer.PixelBuffer
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.SharperSink

/** How long a zoomed page rests before its sharper image is asked for. */
const val SHARPER_DELAY_MILLIS = 150L

/** The most pages that hold sharper strips at once. */
private const val SHARPER_PAGES = 2

/**
 * How many times as much of the screen a page covers as a page that holds sharper strips before it
 * takes that page's place, so a scroll back and forth around a boundary decodes nothing again.
 */
private const val DISPLACING_COVER = 2f

/** Where sharper images are decoded: one at a time, in the order they are asked for. */
val SharperDispatcher = Dispatchers.IO.limitedParallelism(1)

/**
 * What the viewer has on the screen: the pages of the current visit, how much of the screen each
 * page that is wanted sharp covers, and whether the pages scroll.
 */
internal data class SharperView(
  val visited: Set<Int>,
  val covered: Map<Int, Float>,
  val scrolling: Boolean,
)

/** The pager's view: the settled page. */
internal fun pagerView(pager: PagerState): SharperView {
  val settled = pager.settledPage
  return SharperView(setOf(settled), mapOf(settled to 1f), pager.isScrollInProgress)
}

/**
 * The column's view: its visible pages are visited, and those inside the part of it that [zoom]
 * puts on the screen are wanted.
 */
internal fun columnView(list: LazyListState, zoom: ZoomState): SharperView {
  val height = zoom.viewport.height
  val top = (-zoom.offset.y - height / 2f) / zoom.scale + height / 2f
  val bottom = top + height / zoom.scale
  val items = list.layoutInfo.visibleItemsInfo
  val covered = buildMap {
    for (item in items) {
      val cover = min(bottom, (item.offset + item.size).toFloat()) - max(top, item.offset.toFloat())
      if (cover > 0f) put(item.index, cover)
    }
  }
  return SharperView(items.mapTo(HashSet()) { it.index }, covered, list.isScrollInProgress)
}

/** A page with more pixels than [bitmap], drawn over [portion] of the width of [zoom]'s content. */
private data class Drawn(
  val image: ULong,
  val bitmap: PageBitmap,
  val zoom: ZoomState,
  val portion: Float,
) {
  val width: Float
    get() = zoom.content.width * portion * zoom.scale
}

/** The sharper image to ask for: page [index] as it is drawn, [width] pixels wide. */
private data class Ask(val index: Int, val page: Drawn, val width: Float)

/**
 * The sharper strips of the pages [reader]'s viewer draws wider than their pixels. A wanted page
 * that has rested for [SHARPER_DELAY_MILLIS] is decoded again, one page at a time and once in a
 * visit, and keeps the strips until the visit ends. Used on the main thread.
 */
@Stable
internal class SharperPages(private val reader: ReaderInterface) {
  private val drawn = mutableStateMapOf<Int, Drawn>()
  private val held = mutableStateMapOf<Int, PageBitmap>()

  /** The images Rust has no sharper pixels of in this visit, by their page. */
  private val refused = mutableStateMapOf<Int, ULong>()
  private var asking by mutableStateOf<Ask?>(null)
  private var forgotten = false

  /**
   * Page [index] draws [bitmap], the pixels of image [image], over [portion] of the width of
   * [zoom]'s content while this is in the composition; a null [image] has no sharper pixels.
   */
  @Composable
  fun Draws(index: Int, image: ULong?, bitmap: PageBitmap, zoom: ZoomState, portion: Float) {
    if (image == null) return
    val page = Drawn(image, bitmap, zoom, portion)
    DisposableEffect(this, index, page) {
      drawn[index] = page
      onDispose { if (drawn[index] == page) drawn.remove(index) }
    }
  }

  /** Keeps the strips in step with what [view] reads, until cancelled. */
  suspend fun follow(view: () -> SharperView) = coroutineScope {
    launch { snapshotFlow(view).collect(::keep) }
    val fetches = this
    snapshotFlow { next(view()) }
      .collectLatest { ask ->
        if (ask != null) {
          delay(SHARPER_DELAY_MILLIS)
          asking = ask
          fetches.launch { fetch(ask, view) }
        }
      }
  }

  /** Gives up every strip and the decode that runs. */
  fun close() {
    if (asking != null) reader.forgetSharper()
    held.keys.toList().forEach(::drop)
  }

  private fun drop(index: Int) {
    held.remove(index)?.sharper = null
  }

  private fun keep(view: SharperView) {
    for ((index, bitmap) in held.entries.map { it.key to it.value }) {
      val replaced = drawn[index]?.let { it.bitmap !== bitmap } == true
      if (replaced || index !in view.visited) drop(index)
    }
    refused.keys.toList().forEach { if (it !in view.visited) refused.remove(it) }
    val ask = asking
    if (ask != null && !forgotten && ask.index !in view.covered) {
      forgotten = true
      reader.forgetSharper()
    }
  }

  private fun next(view: SharperView): Ask? {
    if (view.scrolling || asking != null) return null
    for ((index, cover) in view.covered.entries.sortedByDescending { it.value }) {
      val page = drawn[index] ?: continue
      if (page.zoom.transforming) continue
      if (held[index] === page.bitmap || refused[index] == page.image) continue
      val width = page.width
      if (width <= page.bitmap.pixelWidth + 1) continue
      if (held.size >= SHARPER_PAGES && displaced(view, cover) == null) continue
      return Ask(index, page, width)
    }
    return null
  }

  /** The page that gives up its strips to a page that covers [cover] of the screen. */
  private fun displaced(view: SharperView, cover: Float): Int? =
    held.keys
      .minByOrNull { view.covered[it] ?: 0f }
      ?.takeIf { cover > DISPLACING_COVER * (view.covered[it] ?: 0f) }

  private suspend fun fetch(ask: Ask, view: () -> SharperView) {
    try {
      val tiles = withContext(SharperDispatcher) { lentTiles(ask) }
      val now = view()
      val cover = now.covered[ask.index] ?: return
      if (drawn[ask.index]?.bitmap !== ask.page.bitmap) return
      if (tiles == null) {
        if (!forgotten) refused[ask.index] = ask.page.image
        return
      }
      if (held.size >= SHARPER_PAGES) drop(displaced(now, cover) ?: return)
      ask.page.bitmap.sharper = tiles
      held[ask.index] = ask.page.bitmap
    } finally {
      asking = null
      forgotten = false
    }
  }

  /** The strips of the sharper image, or null when Rust or the platform gives none. */
  private fun lentTiles(ask: Ask): List<ImageBitmap>? {
    var tiles: List<ImageBitmap>? = null
    reader.pageSharper(
      ask.index.toUInt(),
      ask.page.image,
      object : SharperSink {
        override fun pixels(pixels: PixelBuffer, hardware: Boolean) {
          val width = pixels.width.toInt()
          val height = pixels.height.toInt()
          tiles =
            runCatching { pixelTiles(pixels.address, width, height, hardware, TILE_ROWS) }
              .getOrNull()
        }
      },
    )
    return tiles
  }
}

/** The sharper pages of [reader], following what [view] reads for as long as they are shown. */
@Composable
internal fun rememberSharperPages(reader: ReaderInterface, view: () -> SharperView): SharperPages {
  val pages = remember(reader) { SharperPages(reader) }
  val current = rememberUpdatedState(view)
  DisposableEffect(pages) { onDispose { pages.close() } }
  LaunchedEffect(pages) { pages.follow { current.value() } }
  return pages
}
