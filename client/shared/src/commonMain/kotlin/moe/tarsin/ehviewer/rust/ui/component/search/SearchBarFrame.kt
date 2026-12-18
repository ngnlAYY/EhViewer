package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp

/** The horizontal room the search bar leaves beside its input field. */
private val SearchBarHorizontalPadding = 16.dp

/** The widest input field Material 3 lays out. */
private val SearchBarMaxWidth = 720.dp

/**
 * The frame of a screen's search bar. Collapsed it shows [title], or [hint] while [expanded] or
 * when there is no title; [offsetY] moves the collapsed bar, which a list's scroll drives; the
 * leading button, which [menuModifier] shapes, opens the drawer ([onMenu]) or collapses the bar,
 * and [trailing] ends the input field. [results] is the expanded content. The bar stays below the
 * status bar's room while the status bar is hidden ([stableStatusBars]).
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun EhSearchBar(
  state: TextFieldState,
  title: String,
  hint: String,
  expanded: Boolean,
  onExpandedChange: (Boolean) -> Unit,
  onSearch: (String) -> Unit,
  onMenu: () -> Unit,
  modifier: Modifier = Modifier,
  menuDescription: String? = null,
  backDescription: String? = null,
  menuModifier: Modifier = Modifier,
  offsetY: () -> Int = { 0 },
  trailing: @Composable () -> Unit = {},
  results: @Composable ColumnScope.() -> Unit = {},
) {
  BoxWithConstraints(
    modifier =
      modifier
        .then(if (expanded) Modifier else Modifier.offset { IntOffset(0, offsetY()) })
        .windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Horizontal))
  ) {
    val inputWidth: Dp = (maxWidth - SearchBarHorizontalPadding * 2).coerceAtMost(SearchBarMaxWidth)
    SearchBar(
      inputField = {
        SearchBarDefaults.InputField(
          state = state,
          onSearch = onSearch,
          expanded = expanded,
          onExpandedChange = onExpandedChange,
          modifier = Modifier.widthIn(max = inputWidth).fillMaxWidth(),
          placeholder = {
            Text(
              if (expanded || title.isEmpty()) hint else title,
              overflow = TextOverflow.Ellipsis,
              maxLines = 1,
            )
          },
          leadingIcon = {
            IconButton(
              onClick = { if (expanded) onExpandedChange(false) else onMenu() },
              modifier = menuModifier,
              shapes = IconButtonDefaults.shapes(),
            ) {
              if (expanded) {
                Icon(Icons.AutoMirrored.Default.ArrowBack, contentDescription = backDescription)
              } else {
                Icon(Icons.Default.Menu, contentDescription = menuDescription)
              }
            }
          },
          trailingIcon = trailing,
        )
      },
      expanded = expanded,
      onExpandedChange = onExpandedChange,
      windowInsets = SearchBarDefaults.windowInsets.union(stableStatusBars()),
      content = results,
    )
  }
}
