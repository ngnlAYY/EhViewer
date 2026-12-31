package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import moe.tarsin.ehviewer.rust.ui.component.RollingNumber
import uniffi.ehviewer.NavRegion
import uniffi.ehviewer.NavZone
import uniffi.ehviewer.OverlayBlend
import uniffi.ehviewer.OverlayColor
import uniffi.ehviewer.ReaderTexts

const val NAVIGATION_OVERLAY_TAG = "reader-navigation-overlay"

private const val OVERLAY_FADE_MILLIS = 1000

private fun zoneColor(zone: NavZone): Color =
  when (zone) {
    NavZone.PREVIOUS -> Color(0xCCFF7733)
    NavZone.NEXT -> Color(0xCB84E296)
    NavZone.LEFT -> Color(0xCC7D1128)
    NavZone.RIGHT -> Color(0xCCA6CFD5)
  }

private fun zoneName(zone: NavZone, texts: ReaderTexts): String =
  when (zone) {
    NavZone.PREVIOUS -> texts.zonePrevious
    NavZone.NEXT -> texts.zoneNext
    NavZone.LEFT -> texts.zoneLeft
    NavZone.RIGHT -> texts.zoneRight
  }

@Composable
internal fun NavigationOverlay(
  visible: Boolean,
  regions: List<NavRegion>,
  texts: ReaderTexts,
  modifier: Modifier = Modifier,
) {
  AnimatedVisibility(
    visible = visible && regions.isNotEmpty(),
    enter = fadeIn(tween(OVERLAY_FADE_MILLIS)),
    exit = fadeOut(tween(OVERLAY_FADE_MILLIS)),
  ) {
    BoxWithConstraints(modifier.testTag(NAVIGATION_OVERLAY_TAG)) {
      val fontSize = MaterialTheme.typography.headlineSmall.fontSize
      val style = TextStyle(color = Color.White, fontSize = fontSize)
      val stroke = TextStyle(color = Color.Black, fontSize = fontSize, drawStyle = Stroke(8f))
      regions.forEach { region ->
        val name = zoneName(region.zone, texts)
        Box(
          modifier =
            Modifier.size(
                width = maxWidth * (region.right - region.left),
                height = maxHeight * (region.bottom - region.top),
              )
              .offset(x = maxWidth * region.left, y = maxHeight * region.top)
              .background(zoneColor(region.zone)),
          contentAlignment = Alignment.Center,
        ) {
          Text(name, style = stroke, modifier = Modifier.clearAndSetSemantics {})
          Text(name, style = style)
        }
      }
    }
  }
}

private fun OverlayBlend.toBlendMode(): BlendMode =
  when (this) {
    OverlayBlend.NORMAL -> BlendMode.SrcOver
    OverlayBlend.MULTIPLY -> BlendMode.Multiply
    OverlayBlend.SCREEN -> BlendMode.Screen
    OverlayBlend.OVERLAY -> BlendMode.Overlay
    OverlayBlend.LIGHTEN -> BlendMode.Lighten
    OverlayBlend.DARKEN -> BlendMode.Darken
  }

@Composable
internal fun ReaderContentOverlay(dimming: Int?, color: OverlayColor?) {
  if (dimming != null) {
    Canvas(Modifier.fillMaxSize()) { drawRect(Color.Black, alpha = abs(dimming) / 100f) }
  }
  if (color != null) {
    Canvas(Modifier.fillMaxSize()) {
      drawRect(color = Color(color.argb.toInt()), blendMode = color.blend.toBlendMode())
    }
  }
}

/**
 * The number of the [current] page, whose digits turn when it changes, and the [total], outlined.
 * The current number has the room of the total, so that the text keeps its place.
 */
@Composable
internal fun PageIndicatorText(current: Int, total: Int, modifier: Modifier = Modifier) {
  if (current <= 0 || total <= 0) return
  val base =
    TextStyle(
      color = Color(235, 235, 235),
      fontSize = MaterialTheme.typography.bodySmall.fontSize,
      fontWeight = FontWeight.Bold,
      letterSpacing = 1.sp,
    )
  val stroke = base.copy(color = Color(45, 45, 45), drawStyle = Stroke(width = 4f))
  Row(
    modifier.clearAndSetSemantics { text = AnnotatedString("$current / $total") },
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Box {
      for (style in listOf(stroke, base)) {
        RollingNumber(current, style = style, length = "$total".length)
      }
    }
    Box { for (style in listOf(stroke, base)) Text(" / $total", style = style) }
  }
}
