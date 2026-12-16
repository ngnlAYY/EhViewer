package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** The room a side sheet leaves at the start of the window. */
private val SheetMargin = 112.dp

/** The widest a side sheet gets. */
private val SheetMaxWidth = 360.dp

/** The opacity of the scrim behind a side sheet. */
private const val SCRIM_ALPHA = 0.32f

/** The test tag of a side sheet's scrim. */
const val SIDE_SHEET_SCRIM_TAG = "side-sheet-scrim"

/** The test tag of a side sheet. */
const val SIDE_SHEET_TAG = "side-sheet"

/**
 * A modal sheet at the end of the window: the window less [SheetMargin] wide, at most
 * [SheetMaxWidth], with the corners at its start rounded, over a scrim that dismisses it when
 * tapped.
 */
@Composable
fun SideSheet(
  visible: Boolean,
  onDismissRequest: () -> Unit,
  modifier: Modifier = Modifier,
  content: @Composable ColumnScope.() -> Unit,
) {
  BoxWithConstraints(modifier.fillMaxSize()) {
    val width = (maxWidth - SheetMargin).coerceIn(0.dp, SheetMaxWidth)
    AnimatedVisibility(visible = visible, enter = fadeIn(), exit = fadeOut()) {
      androidx.compose.foundation.layout.Box(
        Modifier.fillMaxSize()
          .background(Color.Black.copy(alpha = SCRIM_ALPHA))
          .clickable(
            interactionSource = remember { MutableInteractionSource() },
            indication = null,
            onClick = onDismissRequest,
          )
          .testTag(SIDE_SHEET_SCRIM_TAG)
      )
    }
    AnimatedVisibility(
      visible = visible,
      modifier = Modifier.align(Alignment.CenterEnd),
      enter = slideInHorizontally { it },
      exit = slideOutHorizontally { it },
    ) {
      Surface(
        modifier = Modifier.fillMaxHeight().width(width).testTag(SIDE_SHEET_TAG),
        shape =
          MaterialTheme.shapes.large.copy(
            topEnd = CornerSize(0.dp),
            bottomEnd = CornerSize(0.dp),
          ),
        color = DrawerDefaults.modalContainerColor,
      ) {
        Column(
          Modifier.windowInsetsPadding(
            WindowInsets.systemBars.only(WindowInsetsSides.Top + WindowInsetsSides.End)
          ),
          content = content,
        )
      }
    }
  }
}
