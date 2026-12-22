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
import kotlinx.coroutines.withContext
import moe.tarsin.ehviewer.rust.ui.image.pixelTiles
import uniffi.ehviewer.PageState
import uniffi.ehviewer.PixelBuffer
import uniffi.ehviewer.PixelSink
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts

/** The aspect ratio of a page while no page of the reader was decoded: width over height. */
private const val PLACEHOLDER_ASPECT = 1f / 1.4125f

/** The width over the height this page takes without an image, or of a reader with none decoded. */
private fun ReaderPage.aspect(): Float =
  size?.let { it.width.toFloat() / it.height.toFloat() } ?: PLACEHOLDER_ASPECT

/** How long a page waits for its image before it shows a spinner, in milliseconds. */
const val SPINNER_DELAY_MILLIS = 150L

/** The tallest strip of a page that is uploaded as one bitmap, so no texture is too big. */
const val TILE_ROWS = 4096

/**
 * A decoded page held as strips of at most [TILE_ROWS] rows, top to bottom; an animated page swaps
 * in the strips of the frame on show.
 */
class PageBitmap(val width: Int, val height: Int, tiles: List<ImageBitmap>) {
  /** The strips of the frame on show. */
  internal var tiles by mutableStateOf(tiles)

  /** Draws the whole page into the size of [this] scope. */
  fun DrawScope.draw(filter: ColorFilter?) {
    val scaleY = size.height / height
    var top = 0
    for (tile in tiles) {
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
 * These pixels as a page of strips of at most [rows] rows, in software bitmaps: Rust keeps the
 * pages the graphics memory does not take. Called inside the call that lends the pixels.
 */
fun PixelBuffer.toPageBitmap(rows: Int = TILE_ROWS): PageBitmap {
  val w = width.toInt()
  val h = height.toInt()
  return PageBitmap(w, h, pixelTiles(address, w, h, hardware = false, rows))
}

/** The page of the pixels [lend] hands to its sink, or null when it hands none. */
private fun lentPage(lend: (PixelSink) -> Boolean): PageBitmap? {
  var page: PageBitmap? = null
  lend(
    object : PixelSink {
      override fun pixels(pixels: PixelBuffer) {
        page = pixels.toPageBitmap()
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

  /** The bitmap of [image] when the page drew that image last. */
  fun of(image: ULong): PageBitmap? = bitmap.takeIf { this.image == image }

  fun keep(image: ULong, bitmap: PageBitmap) {
    this.image = image
    this.bitmap = bitmap
  }
}

/**
 * The bitmap of page [index]'s image whose pixels Rust keeps, or the one the page drew [last] until
 * they are converted. The image is pinned while the page draws it and given back when the page gets
 * another one, stops being ready or leaves; an animated page plays its frames. A bitmap the page
 * already has of this image is drawn again without another conversion.
 */
@Composable
private fun copiedPage(
  reader: ReaderInterface,
  index: UInt,
  state: PageState.Ready,
  last: DrawnPage,
): PageBitmap? {
  val image = state.image
  val drawn = remember(index, image) { last.of(image) }
  val bitmap by
    produceState(drawn ?: last.bitmap, index, image) {
      if (!reader.pinImage(index, image)) return@produceState
      val shown =
        drawn
          ?: withContext(Dispatchers.Default) {
              lentPage { reader.pagePixels(index, image, it) }
            }
            ?.also {
              last.keep(image, it)
              value = it
            }
      if (shown != null && state.frameMillis.size > 1) {
        shown.play(state.frameMillis, state.plays) { frame ->
          withContext(Dispatchers.Default) {
            lentPage { reader.pageFrame(index, image, frame.toUInt(), it) }?.tiles
          }
        }
      }
    }
  DisposableEffect(index, image) { onDispose { reader.imageReleased(index, image) } }
  return bitmap
}

/**
 * Page [page]: its progress while it downloads, a spinner once it has waited [SPINNER_DELAY_MILLIS]
 * for its image, its message and a retry button when it failed, and [ready] with its pixels once it
 * is decoded. The page is requested when it enters the composition and again whenever it falls back
 * to waiting, and it is released when it leaves. A still page the platform keeps is drawn in the
 * composition that finds it ready; the pixels of any other page come from Rust. While the page has
 * no image it draws the one it drew last, and [placeholder] sizes the stand-ins of a page that drew
 * none from the size Rust gives the page, so the page keeps its place.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PageItem(
  reader: ReaderInterface,
  pages: ReaderPages,
  page: ReaderPage,
  texts: ReaderTexts,
  modifier: Modifier = Modifier,
  placeholder: (aspect: Float) -> Modifier = { Modifier.fillMaxWidth().aspectRatio(it) },
  ready: @Composable (PageBitmap) -> Unit,
) {
  val index = page.index.toInt()
  val state = page.state
  val waiting = rememberUpdatedState(state is PageState.Wait)
  LaunchedEffect(index) {
    reader.pageVisible(page.index)
    snapshotFlow { waiting.value }.drop(1).filter { it }.collect { reader.pageVisible(page.index) }
  }
  DisposableEffect(index) { onDispose { reader.pageReleased(page.index) } }
  val standIn = modifier.then(placeholder(page.aspect()))
  val last = remember(index) { DrawnPage() }
  when (state) {
    is PageState.Wait,
    is PageState.Loading -> {
      val kept = last.bitmap
      if (kept != null) {
        ready(kept)
      } else {
        var overdue by remember(index) { mutableStateOf(false) }
        LaunchedEffect(index) {
          delay(SPINNER_DELAY_MILLIS)
          overdue = true
        }
        Box(standIn, contentAlignment = Alignment.Center) {
          if (overdue || state is PageState.Loading) {
            AnimatedContent(
              targetState = state is PageState.Loading,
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
      val bitmap = uploaded ?: copiedPage(reader, page.index, state, last)
      bitmap?.let { ready(it) } ?: Spacer(standIn)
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
