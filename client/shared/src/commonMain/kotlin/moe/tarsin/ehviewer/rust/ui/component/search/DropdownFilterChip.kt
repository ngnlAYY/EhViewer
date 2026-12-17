package moe.tarsin.ehviewer.rust.ui.component.search

import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

/** The test tag of the menu item at [index] of a dropdown chip tagged [tag]. */
fun dropdownItemTag(tag: String, index: Int): String = "$tag-item-$index"

/**
 * A filter chip that opens a menu of [menuItems]: it shows [label] while the first item is selected
 * and the selected item otherwise.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DropdownFilterChip(
  label: String,
  menuItems: List<String>,
  selectedItemIndex: Int,
  onSelectedItemIndexChange: (Int) -> Unit,
  modifier: Modifier = Modifier,
  tag: String = "dropdown",
) {
  var expanded by remember { mutableStateOf(false) }
  ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = { expanded = it }, modifier) {
    FilterChip(
      selected = selectedItemIndex != 0,
      onClick = {},
      label = {
        Text(
          if (selectedItemIndex == 0) label else menuItems.getOrElse(selectedItemIndex) { label }
        )
      },
      modifier = Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable).testTag(tag),
      trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded) },
    )
    ExposedDropdownMenu(
      expanded = expanded,
      onDismissRequest = { expanded = false },
      matchAnchorWidth = false,
    ) {
      menuItems.forEachIndexed { index, item ->
        DropdownMenuItem(
          text = { Text(item) },
          onClick = {
            expanded = false
            onSelectedItemIndexChange(index)
          },
          modifier = Modifier.testTag(dropdownItemTag(tag, index)),
          contentPadding = ExposedDropdownMenuDefaults.ItemContentPadding,
        )
      }
    }
  }
}
