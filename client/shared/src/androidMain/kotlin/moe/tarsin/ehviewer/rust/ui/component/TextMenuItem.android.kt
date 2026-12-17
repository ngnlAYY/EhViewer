package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.text.contextmenu.builder.TextContextMenuBuilderScope
import androidx.compose.foundation.text.contextmenu.builder.item

internal actual fun TextContextMenuBuilderScope.textMenuItem(
  key: Any,
  label: String,
  onClick: () -> Unit,
) =
  item(key = key, label = label) {
    onClick()
    close()
  }
