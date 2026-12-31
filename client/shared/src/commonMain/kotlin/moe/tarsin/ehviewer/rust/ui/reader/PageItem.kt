package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.WavyProgressIndicatorDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import moe.tarsin.ehviewer.rust.ui.image.pixelTiles
import uniffi.ehviewer.PageSize
import uniffi.ehviewer.PageState
import uniffi.ehviewer.PixelBuffer
import uniffi.ehviewer.PixelSink
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts

/** Width over height of a page while no page of the reader was decoded. */
private const val PLACEHOLDER_ASPECT = 1f / 1.4125f

private fun ReaderPage.aspect(): Float =
  size?.let { it.width.toFloat() / it.height.toFloat() } ?: PLACEHOLDER_ASPECT

const val SPINNER_DELAY_MILLIS = 150L

/** The tallest strip of a page that is uploaded as one bitmap, so no texture is too big. */
const val TILE_ROWS = 4096

/**
 * A decoded page of layout size [width] by [height], held as strips of at most [TILE_ROWS] rows,
 * top to bottom; an animated page swaps in the strips of the frame on show. The strips have as many
 * pixels as the layout size or fewer, and a page with fewer may hold [sharper] strips for a while.
 */
class PageBitmap(val width: Int, val height: Int, tiles: List<ImageBitmap>) {
  internal var tiles by mutableStateOf(tiles)

  /** The strips of every pixel of the page, drawn in place of the others while they are held. */
  var sharper by mutableStateOf<List<ImageBitmap>?>(null)
    internal set

  /** How many pixels wide the strips are that the page keeps. */
  val pixelWidth: Int = tiles.firstOrNull()?.width ?: width

  fun DrawScope.draw(filter: ColorFilter?) {
    val drawn = sharper ?: tiles
    val scaleY = size.height / drawn.sumOf { it.height }
    var top = 0
    for (tile in drawn) {
      val bottom = top + tile.height
      val from = (top * scaleY).roundToInt()
      val to = (bottom * scaleY).roundToInt()
      drawImage(
        image = tile,
        srcOffset = IntOffset.Zero,
        srcSize = IntSize(tile.width, tile.height),
        dstOffset = IntOffset(0, from),
        dstSize = IntSize(size.width.roundToInt(), to - from),
        colorFilter = filter,
        filterQuality = FilterQuality.Medium,
      )
      top = bottom
    }
  }
}

/**
 * These pixels as a page of layout size [layout], in strips of at most [TILE_ROWS] rows in software
 * bitmaps: Rust keeps the pages the graphics memory does not take. Called inside the call that
 * lends the pixels.
 */
fun PixelBuffer.toPageBitmap(layout: PageSize): PageBitmap {
  val tiles = pixelTiles(address, width.toInt(), height.toInt(), hardware = false, TILE_ROWS)
  return PageBitmap(layout.width.toInt(), layout.height.toInt(), tiles)
}

private fun lentPage(layout: PageSize, lend: (PixelSink) -> Boolean): PageBitmap? {
  var page: PageBitmap? = null
  lend(
    object : PixelSink {
      override fun pixels(pixels: PixelBuffer) {
        page = pixels.toPageBitmap(layout)
      }
    }
  )
  return page
}

private val InvertMatrix =
  ColorMatrix(
    floatArrayOf(
      -1f,
      0f,
      0f,
      0f,
      255f,
      0f,
      -1f,
      0f,
      0f,
      255f,
      0f,
      0f,
      -1f,
      0f,
      255f,
      0f,
      0f,
      0f,
      1f,
      0f,
    )
  )

/** The filter of the gray scale and inverted colors settings, or null while both are off. */
fun pageColorFilter(settings: ReaderSettingsView): ColorFilter? {
  val matrix = ColorMatrix()
  if (settings.grayScale) matrix.setToSaturation(0f)
  if (settings.invertedColors) matrix *= InvertMatrix
  return if (settings.grayScale || settings.invertedColors) ColorFilter.colorMatrix(matrix)
  else null
}

/** The bitmap a page drew last and the image it is of. */
private class DrawnPage {
  var image: ULong? = null
  var bitmap: PageBitmap? = null

  fun of(image: ULong): PageBitmap? = bitmap.takeIf { this.image == image }

  fun keep(image: ULong, bitmap: PageBitmap) {
    this.image = image
    this.bitmap = bitmap
  }
}

/**
 * The bitmap of page [index]'s image whose pixels Rust keeps, or the one the page drew [last] until
 * they are converted. The image is pinned while the page draws it and given back when the page gets
 * another one, stops being ready or leaves; an animated page plays its frames while it is
 * [visible]. A bitmap the page already has of this image is drawn again without another conversion.
 */
@Composable
private fun copiedPage(
  reader: ReaderInterface,
  index: UInt,
  state: PageState.Ready,
  last: DrawnPage,
  visible: () -> Boolean,
): PageBitmap? {
  val image = state.image
  val drawn = remember(index, image) { last.of(image) }
  val bitmap by
    produceState(drawn ?: last.bitmap, index, image) {
      if (!reader.pinImage(index, image)) return@produceState
      val shown =
        drawn
          ?: withContext(Dispatchers.Default) {
              lentPage(state.layout) { reader.pagePixels(index, image, it) }
            }
            ?.also {
              last.keep(image, it)
              value = it
            }
      if (shown != null && state.frameMillis.size > 1) {
        shown.play(state.frameMillis, state.plays, visible) { frame ->
          withContext(Dispatchers.Default) {
            lentPage(state.layout) { reader.pageFrame(index, image, frame.toUInt(), it) }?.tiles
          }
        }
      }
    }
  DisposableEffect(index, image) { onDispose { reader.imageReleased(index, image) } }
  return bitmap
}

/**
 * Page [page]: its progress while it downloads, a spinner once it has been [visible] for
 * [SPINNER_DELAY_MILLIS] without its image, its message and a retry button when it failed, and
 * [ready] with its pixels once it is decoded, with the identity of their image when the page has
 * more pixels than them. A page that has all its bytes and is being decoded waits like any other.
 * The page is requested when it enters the composition and again whenever it falls back to waiting,
 * and it is released when it leaves. A still page the platform keeps is drawn in the composition
 * that finds it ready; the pixels of any other page come from Rust. While the page has no image it
 * draws the one it drew last, and [placeholder] sizes the stand-ins of a page that drew none from
 * the size Rust gives the page, so the page keeps its place.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PageItem(
  reader: ReaderInterface,
  pages: ReaderPages,
  page: ReaderPage,
  texts: ReaderTexts,
  visible: () -> Boolean,
  placeholder: (aspect: Float) -> Modifier = { Modifier.fillMaxWidth().aspectRatio(it) },
  ready: @Composable (PageBitmap, sharpens: ULong?) -> Unit,
) {
  val index = page.index.toInt()
  val state = page.state
  val waiting = rememberUpdatedState(state is PageState.Wait)
  LaunchedEffect(index) {
    reader.pageVisible(page.index)
    snapshotFlow { waiting.value }.drop(1).filter { it }.collect { reader.pageVisible(page.index) }
  }
  DisposableEffect(index) { onDispose { reader.pageReleased(page.index) } }
  val standIn = placeholder(page.aspect())
  val last = remember(index) { DrawnPage() }
  val seen = rememberUpdatedState(visible)
  when (state) {
    is PageState.Wait,
    is PageState.Loading -> {
      val kept = last.bitmap
      if (kept != null) {
        ready(kept, null)
      } else {
        var overdue by remember(index) { mutableStateOf(false) }
        LaunchedEffect(index) {
          snapshotFlow { seen.value() }.first { it }
          delay(SPINNER_DELAY_MILLIS)
          overdue = true
        }
        val downloading = state is PageState.Loading && state.progress < 1f
        Box(standIn, contentAlignment = Alignment.Center) {
          if (overdue || downloading) {
            AnimatedContent(
              targetState = downloading,
              transitionSpec = { fadeIn() togetherWith fadeOut() },
              label = "progressState",
            ) { determinate ->
              if (determinate) {
                val progress by
                  animateFloatAsState(
                    targetValue = (state as? PageState.Loading)?.progress ?: 0f,
                    animationSpec = WavyProgressIndicatorDefaults.ProgressAnimationSpec,
                    label = "progress",
                  )
                CircularWavyProgressIndicator(progress = { progress })
              } else {
                CircularWavyProgressIndicator()
              }
            }
          }
        }
      }
    }
    is PageState.Ready -> {
      val image = state.image
      val uploaded = remember(image) { pages.uploadedPage(image) }?.also { last.keep(image, it) }
      val bitmap = uploaded ?: copiedPage(reader, page.index, state, last) { seen.value() }
      if (bitmap == null) Spacer(standIn)
      else ready(bitmap, image.takeIf { state.sharper && last.of(image) === bitmap })
    }
    is PageState.Failed -> {
      Box(standIn) {
        Column(
          Modifier.align(Alignment.Center),
          horizontalAlignment = Alignment.CenterHorizontally,
        ) {
          Text(
            text = state.message,
            modifier = Modifier.padding(8.dp),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.bodyMedium,
          )
          Button(
            onClick = { reader.retry(page.index, false) },
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier.padding(8.dp),
          ) {
            Text(texts.retry)
          }
        }
      }
    }
  }
}
