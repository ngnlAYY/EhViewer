package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.coroutines.delay

/**
 * The bytes of an animation's frames a page keeps once shown; a bigger one fetches each frame
 * again.
 */
private const val KEPT_FRAME_BYTES = 64L * 1024 * 1024

/**
 * Plays the animation whose frames show for [millis] each, [plays] times or forever when null, and
 * stops on its last frame. The first frame is on show; [fetch] gives the strips of another frame,
 * or null once the page lost its image, which stops the animation. A frame shows for at least one
 * display frame, and a late frame delays the ones after it instead of being skipped.
 */
internal suspend fun PageBitmap.play(
  millis: List<UInt>,
  plays: UInt?,
  fetch: suspend (Int) -> List<ImageBitmap>?,
) {
  val keep = millis.size.toLong() * width * height * 4 <= KEPT_FRAME_BYTES
  val kept = arrayOfNulls<List<ImageBitmap>>(millis.size)
  if (keep) kept[0] = tiles
  var frame = 0
  var played = 0u
  var shownAt = withFrameMillis { it }
  while (true) {
    val due = shownAt + millis[frame].toLong()
    frame = (frame + 1) % millis.size
    if (frame == 0) {
      played++
      if (plays != null && played >= plays) return
    }
    val next = kept[frame] ?: fetch(frame) ?: return
    if (keep) kept[frame] = next
    val now = withFrameMillis { it }
    if (due > now) delay(due - now)
    tiles = next
    shownAt = maxOf(due, now)
  }
}
