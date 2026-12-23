package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.search.DropdownFilterChip
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.SearchFilterSnapshot

fun categoryChipTag(category: Int): String = "filter-category-$category"

const val LANGUAGE_CHIP_TAG = "filter-language"

const val RATING_CHIP_TAG = "filter-rating"

const val PAGES_CHIP_TAG = "filter-pages"

fun advancedChipTag(option: AdvancedOption): String = "filter-advanced-${option.name}"

@Composable
internal fun SearchFilter(
  filter: SearchFilterSnapshot,
  search: ListSearchInterface,
) {
  Column(Modifier) {
    LazyRow(
      contentPadding = PaddingValues(start = 8.dp, top = 8.dp, end = 16.dp),
      horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
      // An empty first item keeps the row at its start while the chips move.
      item {}
      items(filter.categories, key = { it.category }, contentType = { "category" }) { chip ->
        FilterChip(
          selected = chip.selected,
          onClick = { search.toggleCategory(chip.category) },
          label = { Text(chip.label) },
          modifier = itemAnimation().testTag(categoryChipTag(chip.category)),
        )
      }
    }
    Row(
      modifier =
        Modifier.horizontalScroll(rememberScrollState())
          .padding(horizontal = 16.dp, vertical = 8.dp),
      horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
      DropdownFilterChip(
        label = filter.languages.label,
        menuItems = filter.languages.items,
        selectedItemIndex = filter.languages.selected.toInt(),
        onSelectedItemIndexChange = { search.setLanguage(it - 1) },
        tag = LANGUAGE_CHIP_TAG,
      )
      DropdownFilterChip(
        label = filter.ratings.label,
        menuItems = filter.ratings.items,
        selectedItemIndex = filter.ratings.selected.toInt(),
        onSelectedItemIndexChange = search::setRating,
        tag = RATING_CHIP_TAG,
      )
      FilterChip(
        selected = filter.pagesSelected,
        onClick = search::openPageRange,
        label = { Text(filter.pagesText) },
        modifier = Modifier.testTag(PAGES_CHIP_TAG),
      )
      for (choice in filter.advanced) {
        FilterChip(
          selected = choice.selected,
          onClick = { search.toggleAdvanced(choice.option) },
          label = { Text(choice.label) },
          modifier = Modifier.testTag(advancedChipTag(choice.option)),
        )
      }
    }
  }
}
