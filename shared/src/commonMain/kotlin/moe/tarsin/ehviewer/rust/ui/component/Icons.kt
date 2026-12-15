package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.material.icons.materialIcon
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser

/**
 * The icons the components use that Material's core icon set lacks; the extended set is not used
 * because it adds thousands of classes to the application.
 */
object EhIcons {
  val StarOutline: ImageVector by lazy {
    icon(
      "StarOutline",
      "M22,9.24l-7.19,-0.62L12,2L9.19,8.63L2,9.24l5.46,4.73L5.82,21L12,17.27L18.18,21l-1.63,-7.03L22,9.24z" +
        "M12,15.4l-3.76,2.27l1,-4.28l-3.32,-2.88l4.38,-0.38L12,6.1l1.71,4.04l4.38,0.38l-3.32,2.88l1,4.28L12,15.4z",
    )
  }

  val StarHalf: ImageVector by lazy {
    icon(
      "StarHalf",
      "M22,9.24l-7.19,-0.62L12,2L9.19,8.63L2,9.24l5.46,4.73L5.82,21L12,17.27L18.18,21l-1.63,-7.03L22,9.24z" +
        "M12,15.4V6.1l1.71,4.04l4.38,0.38l-3.32,2.88l1,4.28L12,15.4z",
      autoMirror = true,
    )
  }

  val Download: ImageVector by lazy {
    icon("Download", "M19,9h-4V3H9v6H5l7,7 7,-7zM5,18v2h14v-2H5z")
  }

  val History: ImageVector by lazy {
    icon(
      "History",
      "M13,3c-4.97,0 -9,4.03 -9,9H1l3.89,3.89 0.07,0.14L9,12H6c0,-3.87 3.13,-7 7,-7s7,3.13 7,7 -3.13,7 -7,7" +
        "c-1.93,0 -3.68,-0.79 -4.94,-2.06l-1.42,1.42C8.27,19.99 10.51,21 13,21c4.97,0 9,-4.03 9,-9s-4.03,-9 -9,-9z" +
        "M12,8v5l4.28,2.54 0.72,-1.21 -3.5,-2.08V8H12z",
    )
  }

  val SentimentDissatisfied: ImageVector by lazy {
    icon(
      "SentimentDissatisfied",
      "M15.5,9.5m-1.5,0a1.5,1.5 0,1 1,3 0a1.5,1.5 0,1 1,-3 0",
      "M8.5,9.5m-1.5,0a1.5,1.5 0,1 1,3 0a1.5,1.5 0,1 1,-3 0",
      "M11.99,2C6.47,2 2,6.48 2,12s4.47,10 9.99,10C17.52,22 22,17.52 22,12S17.52,2 11.99,2z" +
        "M12,20c-4.42,0 -8,-3.58 -8,-8s3.58,-8 8,-8 8,3.58 8,8 -3.58,8 -8,8z" +
        "M12,16.5c0.73,0 1.39,0.19 1.97,0.53c0.12,-0.14 0.86,-0.98 1.01,-1.14c-0.85,-0.56 -1.87,-0.89 -2.98,-0.89" +
        "c-1.11,0 -2.13,0.33 -2.99,0.88c0.97,1.09 0.01,0.02 1.01,1.14c0.59,-0.33 1.25,-0.52 1.98,-0.52z",
    )
  }

  /** An icon of one filled path per element of [paths], black before tinting. */
  private fun icon(name: String, vararg paths: String, autoMirror: Boolean = false): ImageVector =
    materialIcon(name = name, autoMirror = autoMirror) {
      paths.fold(this) { builder, path ->
        builder.addPath(
          pathData = PathParser().parsePathString(path).toNodes(),
          fill = SolidColor(Color.Black),
        )
      }
    }
}
