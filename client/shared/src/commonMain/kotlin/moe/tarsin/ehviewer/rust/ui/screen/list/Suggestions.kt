package moe.tarsin.ehviewer.rust.ui.screen.list

import moe.tarsin.ehviewer.rust.ui.component.search.SearchSuggestion
import uniffi.ehviewer.SuggestionRow
import uniffi.ehviewer.SuggestionSource

internal fun List<SuggestionRow>.toSuggestions(): List<SearchSuggestion> = map {
  SearchSuggestion(
    keyword = it.keyword,
    hint = it.hint,
    opensGallery = it.source == SuggestionSource.OPEN_GALLERY,
    deletable = it.source == SuggestionSource.HISTORY,
  )
}
