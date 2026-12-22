package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation

/** The space the search bar's frame takes above the content, below the status bar. */
private val SearchBarSpace = 72.dp

/** The opacity of the status bar's scrim over a light background. */
private const val LIGHT_SCRIM = 0.9f

/** The opacity of the status bar's scrim over a dark background. */
private const val DARK_SCRIM = 0.5f

/** The test tag of the search bar's status bar scrim. */
const val SEARCH_SCRIM_TAG = "search-scrim"

/** The test tag of the search bar's clear button. */
const val SEARCH_CLEAR_TAG = "search-clear"

/** The test tag of the search bar's image search button. */
const val SEARCH_IMAGE_TAG = "search-image"

/** The test tag of the search bar's menu button. */
const val SEARCH_MENU_TAG = "search-menu"

/** The test tag of the suggestion at [row]. */
fun suggestionTag(row: Int): String = "suggestion-$row"

/** The test tag of the delete button of the suggestion at [row]. */
fun suggestionDeleteTag(row: Int): String = "suggestion-delete-$row"

/** One row under the expanded search bar. */
data class SearchSuggestion(
  /** The row's text. */
  val keyword: String,
  /** The row's second line. */
  val hint: String?,
  /** Whether the row opens the gallery of a typed link, which its icon says. */
  val opensGallery: Boolean,
  /** Whether the row is a recorded search with a delete button. */
  val deletable: Boolean,
)

/**
 * How far the collapsed search bar has left the screen. It leaves while the content scrolls down
 * and returns while it scrolls up, up to the height of its frame ([limit]); [connection] watches
 * the content's scroll without consuming it.
 */
@Stable
class SearchBarOffset {
  /** The height of the frame, in pixels; the bar leaves by at most that much. */
  var limit by mutableFloatStateOf(0f)
    internal set

  /** The bar's vertical offset in pixels, from `-limit` to 0. */
  var value by mutableIntStateOf(0)
    private set

  /** Watches the scroll of the content the bar sits over. */
  val connection =
    object : NestedScrollConnection {
      override fun onPostScroll(
        consumed: Offset,
        available: Offset,
        source: NestedScrollSource,
      ): Offset {
        value = (value + consumed.y).roundToInt().coerceIn(-limit.roundToInt(), 0)
        return Offset.Zero
      }
    }

  /** Brings the bar back, as a reload of the list does. */
  fun reset() {
    value = 0
  }
}

/** A [SearchBarOffset] that lives as long as the screen. */
@Composable fun rememberSearchBarOffset(): SearchBarOffset = remember { SearchBarOffset() }

/**
 * A screen under a search bar, as every list screen has one: [content] fills the window, below the
 * padding the bar's frame takes; the bar floats over it with the status bar's scrim, follows the
 * content's scroll through [offset] and expands to the suggestions of the field [state] with
 * [filter] above them. [trailing] ends the collapsed bar; the expanded bar ends with a clear button
 * or, while the field is empty, the image search button. The frame and the scrim keep the status
 * bar's room while the bar is hidden ([stableStatusBars]).
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SearchBarScreen(
  state: TextFieldState,
  title: String,
  hint: String,
  expanded: Boolean,
  onExpandedChange: (Boolean) -> Unit,
  onSearch: (String) -> Unit,
  onMenu: () -> Unit,
  suggestions: List<SearchSuggestion>,
  onSuggestion: (Int) -> Unit,
  onDeleteSuggestion: (Int) -> Unit,
  onImageSearch: () -> Unit,
  modifier: Modifier = Modifier,
  offset: SearchBarOffset = rememberSearchBarOffset(),
  menuModifier: Modifier = Modifier.testTag(SEARCH_MENU_TAG),
  trailing: @Composable () -> Unit = {},
  filter: @Composable (() -> Unit)? = null,
  content: @Composable (PaddingValues) -> Unit,
) {
  val statusTop = stableStatusBars().asPaddingValues().calculateTopPadding()
  val top = statusTop + SearchBarSpace
  val density = LocalDensity.current
  offset.limit = with(density) { top.toPx() }
  val scrim = MaterialTheme.colorScheme.background
  Box(modifier.fillMaxSize()) {
    Box(Modifier.fillMaxSize().nestedScroll(offset.connection)) {
      content(PaddingValues(top = top))
    }
    Box(
      Modifier.align(Alignment.TopCenter)
        .fillMaxWidth()
        .height(statusTop)
        .background(scrim.copy(alpha = if (scrim.luminance() < 0.5f) DARK_SCRIM else LIGHT_SCRIM))
        .testTag(SEARCH_SCRIM_TAG)
    )
    EhSearchBar(
      state = state,
      title = title,
      hint = hint,
      expanded = expanded,
      onExpandedChange = onExpandedChange,
      onSearch = onSearch,
      onMenu = onMenu,
      modifier = Modifier.align(Alignment.TopCenter),
      menuModifier = menuModifier,
      offsetY = { offset.value },
      trailing = {
        if (expanded) {
          AnimatedContent(targetState = state.text.isNotEmpty()) { hasText ->
            if (hasText) {
              IconButton(
                onClick = { state.clearText() },
                modifier = Modifier.testTag(SEARCH_CLEAR_TAG),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(Icons.Default.Close, contentDescription = null)
              }
            } else {
              IconButton(
                onClick = onImageSearch,
                modifier = Modifier.testTag(SEARCH_IMAGE_TAG),
                shapes = IconButtonDefaults.shapes(),
              ) {
                Icon(EhIcons.ImageSearch, contentDescription = null)
              }
            }
          }
        } else {
          Row { trailing() }
        }
      },
    ) {
      filter?.invoke()
      LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom).asPaddingValues(),
      ) {
        // An empty first row keeps the list at its top while rows are prepended.
        item {}
        itemsIndexed(
          suggestions,
          key = { _, it -> "${it.opensGallery}:${it.deletable}:${it.keyword}" },
          contentType = { _, _ -> "suggestion" },
        ) { row, suggestion ->
          ListItem(
            headlineContent = { Text(suggestion.keyword) },
            supportingContent = suggestion.hint?.let { { Text(it) } },
            leadingContent =
              if (suggestion.opensGallery) {
                { Icon(EhIcons.MenuBook, contentDescription = null) }
              } else {
                null
              },
            trailingContent =
              if (suggestion.deletable) {
                {
                  IconButton(
                    onClick = { onDeleteSuggestion(row) },
                    modifier = Modifier.testTag(suggestionDeleteTag(row)),
                    shapes = IconButtonDefaults.shapes(),
                  ) {
                    Icon(Icons.Default.Close, contentDescription = null)
                  }
                }
              } else {
                null
              },
            colors = ListItemDefaults.colors(containerColor = Color.Transparent),
            modifier = itemAnimation().clickable { onSuggestion(row) }.testTag(suggestionTag(row)),
          )
        }
      }
    }
  }
}
