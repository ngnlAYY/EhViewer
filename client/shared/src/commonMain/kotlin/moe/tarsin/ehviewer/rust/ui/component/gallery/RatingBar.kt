package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.component.EhIcons

private val StarColor = Color(0xfff9a825)

/** The most half stars. */
internal const val HALF_STARS = 10

private fun star(index: Int, halves: Int): ImageVector =
  when {
    index * 2 + 1 < halves -> Icons.Default.Star
    index * 2 + 1 == halves -> EhIcons.StarHalf
    else -> EhIcons.StarOutline
  }

/**
 * Five stars for [rating] (0 to 5, in halves), each [starSize] wide with [gap] after it. With
 * [onRatingChange] a tap or a horizontal drag sets the rating.
 */
@Composable
fun RatingBar(
  rating: Float,
  starSize: Dp,
  gap: Dp,
  modifier: Modifier = Modifier,
  onRatingChange: ((Float) -> Unit)? = null,
) {
  val halves = (rating * 2).roundToInt().coerceIn(0, HALF_STARS)
  val density = LocalDensity.current
  val starPx = with(density) { starSize.toPx() }
  val gapPx = with(density) { gap.toPx() }
  fun ratingAt(x: Float): Float =
    ((x * 2 + gapPx) / (starPx + gapPx)).roundToInt().coerceIn(0, HALF_STARS) / 2f
  val input =
    if (onRatingChange == null) {
      modifier
    } else {
      modifier
        .pointerInput(onRatingChange) {
          detectHorizontalDragGestures { change, _ ->
            change.consume()
            onRatingChange(ratingAt(change.position.x))
          }
        }
        .pointerInput(onRatingChange) { detectTapGestures { onRatingChange(ratingAt(it.x)) } }
    }
  Row(modifier = input) {
    repeat(5) {
      Icon(
        imageVector = star(it, halves),
        contentDescription = null,
        modifier = Modifier.size(starSize),
        tint = StarColor,
      )
      Spacer(modifier = Modifier.width(gap))
    }
  }
}

/** The rating of a list item: small stars. */
@Composable
fun ListRating(rating: Float, modifier: Modifier = Modifier) =
  RatingBar(
    rating,
    starSize = 16.dp,
    gap = 1.dp,
    modifier = modifier.padding(top = 1.dp, bottom = 3.dp),
  )

/** The rating a detail page shows. */
@Composable
fun DetailRating(rating: Float, modifier: Modifier = Modifier) =
  RatingBar(rating, starSize = 48.dp, gap = 12.dp, modifier = modifier)

/** The rating the user sets. */
@Composable
fun RatingInput(rating: Float, onRatingChange: (Float) -> Unit, modifier: Modifier = Modifier) =
  RatingBar(
    rating,
    starSize = 48.dp,
    gap = 0.dp,
    modifier = modifier,
    onRatingChange = onRatingChange,
  )
