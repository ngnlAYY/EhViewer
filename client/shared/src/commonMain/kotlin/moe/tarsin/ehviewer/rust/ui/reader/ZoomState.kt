package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateCentroidSize
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.positionChanged
import kotlin.math.abs
import kotlin.math.max

/** Maximum number of per-page [ZoomState] instances retained in the LRU cache. */
const val MAX_ZOOM_STATES = 16

/**
 * Bounded LRU cache of [ZoomState] keyed by page index, capping retained states at [maxSize] while
 * preserving zoom across nearby page turns.
 */
@Stable
class ZoomCache(private val maxSize: Int = MAX_ZOOM_STATES) {
  private val entries = LinkedHashMap<Int, ZoomState>()

  /** The cached [ZoomState] for [index], promoted to most-recently-used, or null. */
  operator fun get(index: Int): ZoomState? = entries.remove(index)?.also { entries[index] = it }

  /** Returns the cached [ZoomState] for [index], or creates and stores one via [create]. */
  fun getOrPut(index: Int, create: () -> ZoomState): ZoomState {
    get(index)?.let {
      return it
    }
    val created = create()
    entries[index] = created
    while (entries.size > maxSize) {
      entries.remove(entries.keys.first())
    }
    return created
  }
}

/** The axis a pager turns along: a drag along it that the page cannot use turns the page. */
enum class PagerAxis {
  Horizontal,
  Vertical,
}

/**
 * The zoom and pan of one page or of a column of pages. The content is [content] big at scale one
 * and sits in a [viewport]; [scale] multiplies it and [offset] moves its center from the viewport's
 * center. Bigger content than the viewport can be panned at scale one, and the offsets are always
 * kept so the content covers the viewport on each axis where it can.
 */
@Stable
class ZoomState(private val maxScale: Float) {
  /** The size of the area the content fills. */
  var viewport by mutableStateOf(Size.Zero)
    private set

  /** The content's size at scale one. */
  var content by mutableStateOf(Size.Zero)
    private set

  /** The zoom, from one to the maximum. */
  var scale by mutableFloatStateOf(1f)
    private set

  /** The content center's distance from the viewport's center. */
  var offset by mutableStateOf(Offset.Zero)
    private set

  private var horizontal = 0f
  private var vertical = 1f

  /** The area the content fills changed to [size]. */
  fun resize(size: Size) {
    viewport = size
    offset = clamp(offset, scale)
  }

  /**
   * Places [content] (its size at scale one). The content starts aligned to the side [horizontal]
   * (1 left, 0 center, -1 right) and [vertical] (1 top, 0 center, -1 bottom) on each axis it
   * overflows. A change of the alignment or the content moves the content back to it.
   */
  fun place(content: Size, horizontal: Float, vertical: Float) {
    val changed =
      content != this.content || horizontal != this.horizontal || vertical != this.vertical
    this.content = content
    this.horizontal = horizontal
    this.vertical = vertical
    if (changed) reset()
  }

  /** Zooms out to scale one and aligns the content. */
  fun reset() {
    scale = 1f
    offset =
      Offset(
        aligned(content.width, viewport.width, horizontal),
        aligned(content.height, viewport.height, vertical),
      )
  }

  /** How far the zoom is between scale one (0) and the maximum (1). */
  val fraction: Float?
    get() =
      if (viewport == Size.Zero || content == Size.Zero) null else (scale - 1f) / (maxScale - 1f)

  /** How far the content reaches over the viewport's left edge, in pixels; null before layout. */
  val remainingLeft: Float?
    get() =
      if (viewport == Size.Zero) null else overflow(content.width, viewport.width) / 2f - offset.x

  /** How far the content reaches over the viewport's right edge, in pixels; null before layout. */
  val remainingRight: Float?
    get() =
      if (viewport == Size.Zero) null else overflow(content.width, viewport.width) / 2f + offset.x

  private fun overflow(size: Float, view: Float) = max(0f, size * scale - view)

  private fun aligned(size: Float, view: Float, align: Float): Float =
    if (size > view) align * (size - view) / 2f else 0f

  private fun clamp(value: Offset, scale: Float): Offset {
    val x = max(0f, content.width * scale - viewport.width) / 2f
    val y = max(0f, content.height * scale - viewport.height) / 2f
    return Offset(value.x.coerceIn(-x, x), value.y.coerceIn(-y, y))
  }

  /**
   * Zooms by [zoom] around [centroid] (from the viewport's center) and pans by [pan]; returns how
   * far the content really moved.
   */
  fun transform(centroid: Offset, pan: Offset, zoom: Float): Offset {
    val next = (scale * zoom).coerceIn(1f, maxScale)
    val point = (centroid - offset) / scale
    val moved = clamp(centroid - point * next + pan, next)
    val before = offset
    scale = next
    offset = moved
    return moved - before
  }

  /** Zooms to [target] around [centroid] (from the viewport's center). */
  fun zoomTo(target: Float, centroid: Offset = Offset.Zero) {
    transform(centroid, Offset.Zero, target / scale)
  }

  /** Pans by [delta], clamped to the content. */
  fun panBy(delta: Offset) {
    offset = clamp(offset + delta, scale)
  }
}

/**
 * Pinch, pan and double-tap-free zoom gestures for [state]. A single finger pans while the content
 * overflows; a drag along [axis] that the content cannot take is left to the pager.
 *
 * With [claimsPinch] the content is a child that scrolls by itself: two fingers are taken before it
 * sees them, also while a first finger already scrolls it.
 */
internal suspend fun PointerInputScope.detectZoomGestures(
  state: ZoomState,
  axis: PagerAxis,
  claimsPinch: Boolean = false,
) {
  awaitEachGesture {
    awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Main)
    var slop = false
    var zoom = 1f
    var pan = Offset.Zero
    // Whether another detector took the gesture.
    var yielded = false
    do {
      val claimed =
        if (claimsPinch) {
          awaitPointerEvent(PointerEventPass.Initial).takeIf { first ->
            first.changes.count { it.pressed } > 1
          }
        } else {
          null
        }
      val event = claimed ?: awaitPointerEvent(PointerEventPass.Main)
      val canceled = event.changes.any { it.isConsumed }
      yielded = canceled || (yielded && claimed == null)
      if (!yielded) {
        val zoomChange = event.calculateZoom()
        val panChange = event.calculatePan()
        if (!slop) {
          zoom *= zoomChange
          pan += panChange
          val zoomMotion = abs(1f - zoom) * event.calculateCentroidSize(useCurrent = false)
          if (
            zoomMotion > viewConfiguration.touchSlop ||
              pan.getDistance() > viewConfiguration.touchSlop
          ) {
            slop = true
          }
        }
        // An event with no pointer held since the one before (a lift, a new touch) has no
        // centroid and moves nothing.
        val centroid = event.calculateCentroid(useCurrent = false)
        if (slop && centroid.isSpecified) {
          val pointers = event.changes.count { it.pressed }
          val moved =
            state.transform(
              centroid - Offset(size.width / 2f, size.height / 2f),
              panChange,
              zoomChange,
            )
          val zoomed = zoomChange != 1f
          val usable =
            pointers > 1 ||
              zoomed ||
              when (axis) {
                PagerAxis.Horizontal ->
                  if (abs(panChange.x) >= abs(panChange.y)) moved.x != 0f else moved.y != 0f
                PagerAxis.Vertical ->
                  if (abs(panChange.y) >= abs(panChange.x)) moved.y != 0f else moved.x != 0f
              }
          if (usable) event.changes.forEach { if (it.positionChanged()) it.consume() }
        }
        // Before the slop too: the child would take the gesture at its own.
        if (claimed != null) {
          event.changes.forEach { if (it.positionChanged()) it.consume() }
        }
      }
    } while ((claimsPinch || !yielded) && event.changes.any { it.pressed })
  }
}
