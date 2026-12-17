package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.text.contextmenu.builder.TextContextMenuBuilderScope

/** Adds an entry with [label] to the text context menu that runs [onClick] and closes the menu. */
internal expect fun TextContextMenuBuilderScope.textMenuItem(
  key: Any,
  label: String,
  onClick: () -> Unit,
)
