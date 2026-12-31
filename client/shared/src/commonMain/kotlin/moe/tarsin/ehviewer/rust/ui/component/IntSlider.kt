package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderDefaults.drawStopIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp

/**
 * A slider over the whole numbers of [valueRange] with [steps] stops between its ends. The stops
 * are drawn only while the window has room for them, so a dense slider shows a plain track.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun IntSlider(
  value: Float,
  onValueChange: (Float) -> Unit,
  valueRange: ClosedFloatingPointRange<Float>,
  steps: Int,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
  onValueChangeFinished: (() -> Unit)? = null,
  interactionSource: MutableInteractionSource = remember { MutableInteractionSource() },
) {
  val colors = SliderDefaults.colors()
  val maxTickCount = maxTickCount()
  Slider(
    value = value,
    onValueChange = onValueChange,
    modifier = modifier,
    enabled = enabled,
    onValueChangeFinished = onValueChangeFinished,
    colors = colors,
    interactionSource = interactionSource,
    steps = steps,
    track = { sliderState ->
      SliderDefaults.Track(
        sliderState = sliderState,
        trackCornerSize = Dp.Unspecified,
        enabled = enabled,
        colors = colors,
        drawTick =
          if (steps < maxTickCount) {
            { offset, color ->
              drawStopIndicator(offset = offset, color = color, size = SliderDefaults.TickSize)
            }
          } else {
            NoTick
          },
      )
    },
    valueRange = valueRange,
  )
}

/** The number of stops that fit a window's width with a gap of one and a half stop widths. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun maxTickCount(): Int =
  with(LocalDensity.current) {
    LocalWindowInfo.current.containerSize.width / (SliderDefaults.TickSize.toPx() * 2.5f).toInt()
  }

private val NoTick: DrawScope.(Offset, Color) -> Unit = { _, _ -> }
