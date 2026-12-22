package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import moe.tarsin.ehviewer.rust.ui.component.SelectItemDialog
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.DetailTag
import uniffi.ehviewer.GalleryDetailScreenInterface

/** The test tag of the tag [value]. */
fun detailTagTag(value: String): String = "detail-tag-$value"

/** The test tag of the row of the tag menu for [name]. */
fun tagActionTag(name: String): String = "tag-action-$name"

/** The tags of the groups, each group on its own rows after the name of its namespace. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DetailTags(
  page: DetailPage,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  if (page.tags.isEmpty()) {
    Text(
      page.noTagsText,
      modifier.fillMaxWidth().padding(8.dp),
      textAlign = TextAlign.Center,
      style = MaterialTheme.typography.bodyLarge,
    )
    return
  }
  Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
    for (group in page.tags) {
      Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TagChip(
          group.namespace_,
          MaterialTheme.colorScheme.primaryContainer,
          MaterialTheme.colorScheme.onPrimaryContainer,
        )
        FlowRow(
          horizontalArrangement = Arrangement.spacedBy(8.dp),
          verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
          for (tag in group.tags) TagItem(tag, screen)
        }
      }
    }
  }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TagItem(tag: DetailTag, screen: GalleryDetailScreenInterface) {
  var menu by remember { mutableStateOf(false) }
  Box {
    val content = MaterialTheme.colorScheme.onTertiaryContainer
    TagChip(
      tag.text,
      MaterialTheme.colorScheme.tertiaryContainer,
      if (tag.weak) content.copy(alpha = 0.5f) else content,
      Modifier.combinedClickable(
          onClick = { screen.tagTapped(tag.value) },
          onLongClick = { menu = true },
        )
        .testTag(detailTagTag(tag.value)),
      underline = tag.solid,
    )
    tag.vote?.let { vote ->
      Text(
        vote,
        Modifier.align(Alignment.TopEnd).padding(horizontal = 2.dp),
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.labelSmallEmphasized.copy(fontSize = 10.sp),
      )
    }
    if (menu) {
      TagMenu(tag.value, screen, onDismiss = { menu = false })
    }
  }
}

@Composable
private fun TagMenu(tag: String, screen: GalleryDetailScreenInterface, onDismiss: () -> Unit) {
  val rows = remember(tag) { screen.tagMenu(tag) }
  SelectItemDialog(
    rows = rows.map { it.label },
    onDismissRequest = onDismiss,
    onPick = { index ->
      onDismiss()
      screen.pickTagAction(tag, rows[index].action)
    },
    rowTag = { tagActionTag(rows[it].action.name) },
  )
}

@Composable
private fun TagChip(
  text: String,
  container: Color,
  content: Color,
  modifier: Modifier = Modifier,
  underline: Boolean = false,
) {
  Text(
    text,
    modifier =
      modifier.clip(CircleShape).background(container).padding(horizontal = 12.dp, vertical = 4.dp),
    color = content,
    textDecoration = if (underline) TextDecoration.Underline else null,
    style = MaterialTheme.typography.labelLarge,
  )
}
