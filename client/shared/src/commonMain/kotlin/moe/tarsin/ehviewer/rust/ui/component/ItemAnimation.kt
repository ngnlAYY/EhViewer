package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridItemScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier

/** Whether the rows of the lists animate when they appear, move or leave, as the setting says. */
val LocalAnimateItems = staticCompositionLocalOf { true }

/** The row's animation as it appears, moves and leaves, while the setting animates rows. */
@Composable
fun LazyItemScope.itemAnimation(): Modifier =
  if (LocalAnimateItems.current) Modifier.animateItem() else Modifier

/** The cell's animation as it appears, moves and leaves, while the setting animates rows. */
@Composable
fun LazyGridItemScope.itemAnimation(): Modifier =
  if (LocalAnimateItems.current) Modifier.animateItem() else Modifier

/** The cell's animation as it appears, moves and leaves, while the setting animates rows. */
@Composable
fun LazyStaggeredGridItemScope.itemAnimation(): Modifier =
  if (LocalAnimateItems.current) Modifier.animateItem() else Modifier

/**
 * The fade of a row that a drag moves itself, while the setting animates rows: it fades in and out
 * but does not animate its placement, which the drag already shows.
 */
@Composable
fun LazyItemScope.draggedItemAnimation(): Modifier =
  if (LocalAnimateItems.current) Modifier.animateItem(placementSpec = null) else Modifier
