package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.TwoRowsTopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.LastBaseline
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

const val BACK_TAG = "back-button"

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun BackButton(onClick: () -> Unit) {
  IconButton(
    onClick = onClick,
    modifier = Modifier.testTag(BACK_TAG),
    shapes = IconButtonDefaults.shapes(),
  ) {
    Icon(Icons.AutoMirrored.Default.ArrowBack, contentDescription = null)
  }
}

/** The smallest size a [BarTitle] shrinks to before it is cut. */
private val BarTitleMinSize = 14.sp

/**
 * The title of a bar with one row: one line, in smaller type where the bar is too narrow for it,
 * and cut with an ellipsis where that is not enough.
 */
@Composable
internal fun BarTitle(title: String, modifier: Modifier = Modifier) {
  Text(
    text = title,
    modifier = modifier,
    maxLines = 1,
    overflow = TextOverflow.Ellipsis,
    autoSize =
      TextAutoSize.StepBased(
        minFontSize = BarTitleMinSize,
        maxFontSize = LocalTextStyle.current.fontSize,
        stepSize = 1.sp,
      ),
  )
}

/** The space under the baseline of an expanded title, where the bar has room for it. */
private val ExpandedTitleBaseline = 24.dp

/** The height the expanded bar adds under the collapsed one for a title of one line. */
private val ExpandedTitleRow = 48.dp

/**
 * The padding under an expanded title: what Material gives a title of one line, kept for a title of
 * two, whose second line makes the bar higher.
 */
private fun Modifier.expandedTitlePadding(): Modifier = layout { measurable, constraints ->
  val title = measurable.measure(constraints)
  val line = title.height - (title[LastBaseline] - title[FirstBaseline])
  val padding =
    minOf(
        ExpandedTitleBaseline.roundToPx() - (title.height - title[LastBaseline]),
        ExpandedTitleRow.roundToPx() - line,
      )
      .coerceAtLeast(0)
  layout(title.width, title.height + padding) { title.place(0, 0) }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhTopAppBar(
  title: String,
  modifier: Modifier = Modifier,
  onBack: (() -> Unit)? = null,
  actions: @Composable RowScope.() -> Unit = {},
  scrollBehavior: TopAppBarScrollBehavior? = null,
) {
  TopAppBar(
    title = { BarTitle(title) },
    modifier = modifier,
    navigationIcon = { onBack?.let { BackButton(it) } },
    actions = actions,
    scrollBehavior = scrollBehavior,
  )
}

/**
 * A bar that collapses as the content scrolls. Its title has at most two lines while expanded and
 * one while collapsed, each cut with an ellipsis; a screen reader hears it whole.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun EhCollapsingTopAppBar(
  title: String,
  scrollBehavior: TopAppBarScrollBehavior,
  modifier: Modifier = Modifier,
  onBack: (() -> Unit)? = null,
  actions: @Composable RowScope.() -> Unit = {},
) {
  TwoRowsTopAppBar(
    title = { expanded ->
      Text(
        text = title,
        modifier = if (expanded) Modifier.expandedTitlePadding() else Modifier,
        maxLines = if (expanded) 2 else 1,
        overflow = TextOverflow.Ellipsis,
      )
    },
    modifier = modifier,
    navigationIcon = { onBack?.let { BackButton(it) } },
    actions = actions,
    scrollBehavior = scrollBehavior,
  )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun drawerTopAppBarColors(): TopAppBarColors =
  TopAppBarDefaults.topAppBarColors(
    containerColor = DrawerDefaults.modalContainerColor,
    scrolledContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
  )

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhDrawerTopAppBar(title: String, modifier: Modifier = Modifier) {
  TopAppBar(
    title = { BarTitle(title) },
    modifier = modifier,
    windowInsets = WindowInsets(),
    colors = drawerTopAppBarColors(),
  )
}
