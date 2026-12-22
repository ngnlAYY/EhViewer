package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import uniffi.ehviewer.EntrySearchInterface

/**
 * A [SearchBarScreen] of an entry's search bar: it keeps the field in step with Rust's [text] and
 * sends the bar's inputs to [bar]. [expanded] and [suggestions] are what Rust shows.
 */
@Composable
fun BoundSearchBar(
  bar: EntrySearchInterface,
  text: String,
  expanded: Boolean,
  suggestions: List<SearchSuggestion>,
  title: String,
  hint: String,
  onMenu: () -> Unit,
  offset: SearchBarOffset = rememberSearchBarOffset(),
  menuModifier: Modifier = Modifier.testTag(SEARCH_MENU_TAG),
  trailing: @Composable () -> Unit = {},
  filter: @Composable (() -> Unit)? = null,
  content: @Composable (PaddingValues) -> Unit,
) {
  val field = rememberTextFieldState()
  FollowSearchText(field, text, bar::setText)
  SearchBarScreen(
    state = field,
    title = title,
    hint = hint,
    expanded = expanded,
    onExpandedChange = bar::setExpanded,
    onSearch = bar::submit,
    onMenu = onMenu,
    suggestions = suggestions,
    onSuggestion = { bar.tapSuggestion(it.toUInt()) },
    onDeleteSuggestion = { bar.deleteSuggestion(it.toUInt()) },
    onImageSearch = bar::openImageSearch,
    offset = offset,
    menuModifier = menuModifier,
    trailing = trailing,
    filter = filter,
    content = content,
  )
}
