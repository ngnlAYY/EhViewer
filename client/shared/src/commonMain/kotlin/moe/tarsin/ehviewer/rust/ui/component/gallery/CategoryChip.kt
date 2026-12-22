package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ShapeDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import com.materialkolor.hct.Hct
import moe.tarsin.ehviewer.rust.ui.LocalHarmonizeCategoryColor
import uniffi.ehviewer.CategoryColor

/** The tone above which a badge reads as light. */
private const val LIGHT_TONE = 70.0

/**
 * The harmonized colors solved so far, keyed by the table color and the container color they take
 * after. A theme has about a dozen of them, which every card shares.
 */
private val harmonized = HashMap<Long, Color>()

/** Whether each color a badge was drawn on reads as light. */
private val lightBadges = HashMap<Int, Boolean>()

/**
 * The color of [badge]: Rust's table color, with the hue kept and the chroma and tone of the
 * theme's primary container when the setting harmonizes the colors.
 */
@Composable
@ReadOnlyComposable
fun categoryColor(badge: CategoryColor): Color {
  val argb = badge.argb.toInt()
  if (!LocalHarmonizeCategoryColor.current) return Color(argb)
  val container = MaterialTheme.colorScheme.primaryContainer.toArgb()
  val key = (argb.toLong() shl 32) or (container.toLong() and 0xFFFFFFFFL)
  return harmonized.getOrPut(key) {
    val from = Hct.fromInt(argb)
    val to = Hct.fromInt(container)
    Color(Hct.from(from.hue, to.chroma, to.tone).toInt())
  }
}

/** The text color on [color]: the surface color when its lightness opposes the scheme's. */
@Composable
@ReadOnlyComposable
fun categoryTextColor(color: Color): Color {
  val argb = color.toArgb()
  val light = lightBadges.getOrPut(argb) { Hct.fromInt(argb).tone > LIGHT_TONE }
  return if (isSystemInDarkTheme() == light) {
    MaterialTheme.colorScheme.surface
  } else {
    LocalContentColor.current
  }
}

/** The category's label on its badge color, as the gallery lists show it. */
@Composable
fun CategoryChip(badge: CategoryColor, modifier: Modifier = Modifier) {
  val color = categoryColor(badge)
  Text(
    text = badge.label,
    modifier =
      modifier
        .clip(ShapeDefaults.Small)
        .background(color)
        .padding(vertical = 2.dp, horizontal = 8.dp),
    color = categoryTextColor(color),
  )
}
