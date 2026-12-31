package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first

/**
 * The bytes of an animation's frames a page keeps once shown; a bigger one fetches each frame
 * again.
 */
private const val KEPT_FRAME_BYTES = 64L * 1024 * 1024

/**
 * Plays the animation whose frames show for [millis] each, [plays] times or forever when null, and
 * stops on its last frame. Frames advance only while [visible], a read of snapshot state, so a
 * limited animation is not over before it is seen. The first frame is on show; [fetch] gives the
 * strips of another frame, or null when it cannot, which ends that play early: a damaged frame
 * leaves the ones before it looping. The animation stops when no second frame can be had. A frame
 * shows for at least one display frame, and a late frame delays the ones after it instead of being
 * skipped.
 */
internal suspend fun PageBitmap.play(
  millis: List<UInt>,
  plays: UInt?,
  visible: () -> Boolean,
  fetch: suspend (Int) -> List<ImageBitmap>?,
) {
  val keep = millis.size.toLong() * width * height * 4 <= KEPT_FRAME_BYTES
  val kept = arrayOfNulls<List<ImageBitmap>>(millis.size)
  if (keep) kept[0] = tiles
  var frame = 0
  var played = 0u
  var shownAt = onScreen(visible)
  while (true) {
    // The frame on show keeps its whole time once the page is back.
    if (!visible()) shownAt = onScreen(visible)
    val due = shownAt + millis[frame].toLong()
    frame = (frame + 1) % millis.size
    var next = if (frame == 0) null else kept[frame] ?: fetch(frame)
    if (next == null) {
      // The first frame alone does not move.
      if (frame == 1) return
      frame = 0
      played++
      if (plays != null && played >= plays) return
      next = kept[0] ?: fetch(0) ?: return
    }
    if (keep) kept[frame] = next
    val now = withFrameMillis { it }
    if (due > now) delay(due - now)
    tiles = next
    shownAt = maxOf(due, now)
  }
}

/** Waits until the page is [visible] and gives the time of the display frame it is then on. */
private suspend fun onScreen(visible: () -> Boolean): Long {
  snapshotFlow(visible).first { it }
  return withFrameMillis { it }
}
