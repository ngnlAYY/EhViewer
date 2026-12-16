package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.Transition
import androidx.compose.animation.core.animateOffset
import androidx.compose.animation.core.updateTransition
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.sin

/** The radius of the circle the digits turn on; it sets the speed of a roll. */
private const val RADIUS = 100f

/** The angle between two neighbouring digits on the circle. */
private const val GAP = (2 * PI / 10).toFloat()

/** The angle of the digit 0. */
private const val ZERO_ANGLE = -(PI / 2 - GAP / 2).toFloat()

/**
 * The distance of the blank from the circle's center, in radii: as far from 0 and 1 as they are
 * from each other.
 */
private const val BLANK_DISTANCE = 1.528f

/** The digit places a column holds: a digit and a blank below it, ten times. */
private const val CELLS_PER_DIGIT = 2

/** The point a digit, or the blank where [digit] is null, takes on the circle. */
private fun pointOf(digit: Int?): Offset =
  if (digit == null) {
    Offset(0f, -BLANK_DISTANCE) * RADIUS
  } else {
    val angle = ZERO_ANGLE - digit * GAP
    Offset(cos(angle), sin(angle)) * RADIUS
  }

/** Where the column of digits rests for [point]: the digit's number, -1 and 10 being the blank. */
private fun numberOf(point: Offset): Float {
  val turned = ZERO_ANGLE - atan2(point.y, point.x)
  val angle = (turned - 2 * PI * floor(turned / (2 * PI))).toFloat()
  return if (angle > 9 * GAP) {
    val past = angle - 9 * GAP - GAP / 2
    if (past > 0) past / GAP * 2 - 1 else 10 + past / GAP * 2
  } else {
    angle / GAP
  }
}

/** The size of the widest and highest digit of [style]. */
@Composable
private fun digitSize(style: TextStyle): DpSize {
  val measurer = rememberTextMeasurer()
  val density = LocalDensity.current
  return remember(style, measurer, density) {
    with(density) {
      val sizes = "0123456789".map { measurer.measure(it.toString(), style).size }
      DpSize(sizes.maxOf { it.width }.toDp(), sizes.maxOf { it.height }.toDp())
    }
  }
}

/** The digit at [place] counting from the right of [text], or null before its first digit. */
private fun digitAt(text: String, place: Int): Int? =
  text.getOrNull(text.length - 1 - place)?.digitToInt()

/**
 * A number whose digits turn like wheels when it changes. Every digit has a cell as wide and high
 * as the widest digit; with [length] cells the number is right aligned and the row keeps its width.
 * With [separator] a comma parts each group of three digits.
 */
@Composable
fun RollingNumber(
  number: Int,
  modifier: Modifier = Modifier,
  color: Color = Color.Unspecified,
  style: TextStyle = LocalTextStyle.current,
  separator: Boolean = false,
  length: Int? = null,
) {
  val negative = number < 0
  val text = remember(number) { abs(number).toString() }
  val transition = updateTransition(text)
  val textStyle =
    style
      .copy(color = color.takeIf { it != Color.Unspecified } ?: LocalContentColor.current)
      .copy(letterSpacing = TextUnit.Unspecified)
  val cell = digitSize(style)
  val places = max(transition.currentState.length, transition.targetState.length)
  val cells = max(length ?: 0, places + if (negative) 1 else 0)
  Row(
    modifier =
      modifier.clipToBounds().clearAndSetSemantics {
        this.text = AnnotatedString(if (separator) grouped(number) else number.toString())
      },
    verticalAlignment = Alignment.Top,
  ) {
    repeat(cells - places - if (negative) 1 else 0) { Spacer(Modifier.size(cell)) }
    if (negative) Text("-", Modifier.size(cell), style = textStyle, textAlign = TextAlign.Center)
    for (place in places - 1 downTo 0) {
      Wheel(transition, place, cell, textStyle)
      if (separator && place != 0 && place % 3 == 0) {
        Text(",", Modifier.size(cell), style = textStyle, textAlign = TextAlign.Center)
      }
    }
  }
}

/** [number] with a comma before each group of three digits. */
private fun grouped(number: Int): String {
  val digits = abs(number.toLong()).toString().reversed().chunked(3).joinToString(",").reversed()
  return if (number < 0) "-$digits" else digits
}

/** The digit of [place] on its wheel, rolling when the number changes. */
@Composable
private fun Wheel(transition: Transition<String>, place: Int, cell: DpSize, style: TextStyle) {
  val point by transition.animateOffset { digitText -> pointOf(digitAt(digitText, place)) }
  val density = LocalDensity.current
  val height = with(density) { cell.height.roundToPx() }
  Box(Modifier.size(cell).clipToBounds()) {
    Column(
      Modifier.wrapContentHeight(Alignment.Top, unbounded = true).layout { measurable, constraints
        ->
        val placeable = measurable.measure(constraints)
        layout(placeable.width, placeable.height) {
          placeable.place(IntOffset(0, -(height * CELLS_PER_DIGIT * numberOf(point)).toInt()))
        }
      }
    ) {
      repeat(10) { digit ->
        Text("$digit", Modifier.size(cell), style = style, textAlign = TextAlign.Center)
        Spacer(Modifier.size(cell))
      }
    }
  }
}
