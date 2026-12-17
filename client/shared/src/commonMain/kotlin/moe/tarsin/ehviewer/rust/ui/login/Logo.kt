package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.group
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

private val Yellow = Color(0xFFFBBD06)
private val Green = Color(0xFF35AA53)
private val Blue = Color(0xFF4586F3)
private val Red = Color(0xFFEB4334)

/** The application's logo: the letter E drawn with round strokes, on a 108 by 108 viewport. */
val EhLogo: ImageVector by lazy {
  ImageVector.Builder(
      name = "EhLogo",
      defaultWidth = 108.dp,
      defaultHeight = 108.dp,
      viewportWidth = 108f,
      viewportHeight = 108f,
    )
    .apply {
      group(scaleX = 0.7425f, scaleY = 0.7425f, translationX = 30.68f, translationY = 30.68f) {
        stroke(Yellow) {
          moveTo(11f, 9f)
          horizontalLineTo(34f)
        }
        stroke(Yellow) {
          moveTo(11f, 54f)
          horizontalLineTo(23f)
        }
        stroke(Green) {
          moveTo(11f, 9f)
          lineTo(11f, 54f)
        }
        stroke(Yellow) {
          moveTo(11f, 31f)
          lineTo(52f, 31f)
        }
        stroke(Blue) {
          moveTo(52f, 31f)
          lineTo(52f, 54f)
        }
        stroke(Red) {
          moveTo(34f, 21f)
          lineTo(34f, 54f)
        }
        path(fill = SolidColor(Yellow), pathFillType = PathFillType.EvenOdd) {
          moveTo(15f, 35f)
          horizontalLineTo(11f)
          curveTo(8.791f, 35f, 7f, 33.209f, 7f, 31f)
          curveTo(7f, 28.791f, 8.791f, 27f, 11f, 27f)
          horizontalLineTo(15f)
          verticalLineTo(35f)
          close()
        }
      }
    }
    .build()
}

private fun androidx.compose.ui.graphics.vector.ImageVector.Builder.stroke(
  color: Color,
  build: androidx.compose.ui.graphics.vector.PathBuilder.() -> Unit,
) =
  path(
    stroke = SolidColor(color),
    strokeLineWidth = 8f,
    strokeLineCap = StrokeCap.Round,
    pathBuilder = build,
  )
