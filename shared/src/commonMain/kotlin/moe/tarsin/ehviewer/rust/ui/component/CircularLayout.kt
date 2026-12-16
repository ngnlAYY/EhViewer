package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.FloatExponentialDecaySpec
import androidx.compose.animation.core.animateDecay
import androidx.compose.foundation.gestures.draggable2D
import androidx.compose.foundation.gestures.rememberDraggable2DState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val FULL_TURN = (PI * 2).toFloat()
private const val HALF_TURN = PI.toFloat()
private const val QUARTER_TURN = (PI / 2).toFloat()

/** The share of the width the items' circle takes as its radius. */
private const val RADIUS_SHARE = 0.4f

/** The rotation the last circle ended with, which the next one starts with. */
private var lastTurn = 0f

/** The angle from [from] to [to], the short way round, in radians. */
internal fun turnBetween(from: Offset, to: Offset): Float {
  var turn = atan2(to.y, to.x) - atan2(from.y, from.x)
  if (turn > HALF_TURN) turn -= FULL_TURN
  if (turn < -HALF_TURN) turn += FULL_TURN
  return turn
}

/**
 * A circle of items around the first one, which sits in the center. The ring starts with its first
 * item at the top, turns with a drag around the center and goes on turning after a fling; the next
 * circle starts where this one stopped.
 */
@Composable
fun CircularLayout(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
  var turn by remember { mutableFloatStateOf(lastTurn) }
  DisposableEffect(Unit) { onDispose { lastTurn = turn } }
  val scope = rememberCoroutineScope()
  var size by remember { mutableStateOf(IntSize.Zero) }
  var pointer by remember { mutableStateOf<Offset?>(null) }
  var fling by remember { mutableStateOf<Job?>(null) }
  val drag = rememberDraggable2DState { change ->
    pointer?.let { from ->
      val to = from + change
      pointer = to
      turn += turnBetween(from, to)
    }
  }
  Layout(
    content = content,
    modifier =
      modifier
        .onSizeChanged { size = it }
        .draggable2D(
          state = drag,
          onDragStarted = { start ->
            fling?.cancel()
            pointer = start - Offset(size.width / 2f, size.height / 2f)
          },
          onDragStopped = { velocity ->
            val from = pointer
            pointer = null
            if (from != null && from.getDistance() > 0f) {
              val distance = from.getDistance()
              val tangent = Offset(-from.y / distance, from.x / distance)
              val omega = (velocity.x * tangent.x + velocity.y * tangent.y) / distance
              fling = scope.launch {
                animateDecay(turn, omega, FloatExponentialDecaySpec()) { value, _ ->
                  turn = value
                }
              }
            }
          },
        ),
  ) { measurables, constraints ->
    val radius = constraints.maxWidth * RADIUS_SHARE
    val itemConstraints = constraints.copy(minWidth = 0, minHeight = 0)
    val placeables = measurables.map { it.measure(itemConstraints) }
    val ring = placeables.drop(1)
    val step = FULL_TURN / ring.size
    layout(constraints.minWidth, constraints.minHeight) {
      placeables.firstOrNull()?.let {
        it.place(constraints.maxWidth / 2 - it.width / 2, constraints.maxHeight / 2 - it.height / 2)
      }
      ring.forEachIndexed { index, placeable ->
        val angle = step * index - QUARTER_TURN + turn
        placeable.place(
          x = (radius * cos(angle) + constraints.maxWidth / 2 - placeable.width / 2).roundToInt(),
          y = (radius * sin(angle) + constraints.maxHeight / 2 - placeable.height / 2).roundToInt(),
        )
      }
    }
  }
}
