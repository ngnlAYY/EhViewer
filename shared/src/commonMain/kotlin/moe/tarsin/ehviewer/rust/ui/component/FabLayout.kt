package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** How long the buttons take to open, close, show and hide, in milliseconds. */
private const val FAB_MILLIS = 300

/** The rotation of the main button's icon while the buttons are closed, in degrees. */
private const val CLOSED_ROTATION = -135f

/** The space one small button takes in the column above the main button: its height and 16 dp. */
private val FabInterval = 56.dp

/** The gap between the main button and the nearest small one: half the difference in height. */
private val FabGap = 8.dp

/** The test tag of the main button. */
const val FAB_MAIN_TAG = "fab-main"

/** The test tag of a small button. */
fun fabTag(index: Int): String = "fab-$index"

/**
 * The action buttons of a list: a main button that opens the small buttons of [icons] above it, the
 * first one the farthest. [hidden] scales the whole layout away; [onClick] gets the index of a
 * small button.
 */
@Composable
fun FabLayout(
  icons: List<ImageVector>,
  expanded: Boolean,
  hidden: Boolean,
  onExpandedChange: (Boolean) -> Unit,
  onClick: (Int) -> Unit,
  modifier: Modifier = Modifier,
) {
  val fraction by animateFloatAsState(if (expanded) 1f else 0f, tween(FAB_MILLIS))
  val rotation by animateFloatAsState(if (expanded) 0f else CLOSED_ROTATION, tween(FAB_MILLIS))
  AnimatedVisibility(
    visible = !hidden,
    modifier = modifier,
    enter = scaleIn(tween(FAB_MILLIS)) + fadeIn(tween(FAB_MILLIS)),
    exit = scaleOut(tween(FAB_MILLIS)) + fadeOut(tween(FAB_MILLIS)),
  ) {
    Box(contentAlignment = Alignment.BottomEnd) {
      if (expanded || fraction > 0f) {
        icons.forEachIndexed { index, icon ->
          SmallFloatingActionButton(
            onClick = { onClick(index) },
            modifier =
              Modifier.padding(20.dp)
                .offset(y = -(FabInterval * (icons.size - index) + FabGap) * fraction)
                .alpha(fraction)
                .testTag(fabTag(index)),
          ) {
            Icon(icon, contentDescription = null)
          }
        }
      }
      FloatingActionButton(
        onClick = { onExpandedChange(!expanded) },
        modifier = Modifier.padding(16.dp).testTag(FAB_MAIN_TAG),
      ) {
        Icon(Icons.Default.Close, contentDescription = null, modifier = Modifier.rotate(rotation))
      }
    }
  }
}
