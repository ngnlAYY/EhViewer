package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.MarqueeSpacing
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Badge
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhBottomSheet
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.NoticeDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.HALF_STARS
import moe.tarsin.ehviewer.rust.ui.component.gallery.RatingInput
import moe.tarsin.ehviewer.rust.ui.rememberDialogFieldState
import uniffi.ehviewer.ArchiveItem
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.GalleryDetailScreenInterface
import uniffi.ehviewer.InfoAction
import uniffi.ehviewer.TorrentRow

/** The test tag of the field of new tags. */
const val ADD_TAG_FIELD_TAG = "add-tag-field"

/** The test tag of the button that takes the typed tags. */
const val ADD_TAG_BUTTON_TAG = "add-tag-button"

/** The test tag of the information row [index]. */
fun infoRowTag(index: Int): String = "info-row-$index"

/** The test tag of the torrent [index]. */
fun torrentTag(index: Int): String = "torrent-$index"

/** The test tag of the archive with the source [source]. */
fun archiveTag(source: Int): String = "archive-$source"

/** The test tag of the rating dialog's stars. */
const val RATING_INPUT_TAG = "rating-input"

/** The width of the content of a dialog that asks for input: the dialog is 328dp wide. */
private val DialogContentWidth = 280.dp

/** The dialog the detail page shows; its answers go to [screen]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun GalleryDetailDialogs(
  dialog: DetailDialog,
  screen: GalleryDetailScreenInterface,
  labels: DialogLabels,
) {
  when (dialog) {
    is DetailDialog.AddTags -> AddTagsDialog(dialog, screen, labels)
    is DetailDialog.ConfirmClearCache ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = dialog.confirmText,
        dismissText = labels.dismiss,
        onConfirm = screen::confirm,
        onDismiss = screen::dismissDialog,
        title = dialog.title,
      )
    is DetailDialog.DownloadFirst ->
      NoticeDialog(dialog.message, labels.confirm, onDismiss = screen::dismissDialog)
    is DetailDialog.ConfirmBlock ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        onConfirm = screen::confirm,
        onDismiss = screen::dismissDialog,
      )
    is DetailDialog.Rating -> RatingDialog(dialog, screen, labels)
    is DetailDialog.Info -> InfoSheet(dialog, screen)
    is DetailDialog.Torrents -> TorrentsDialog(dialog, screen)
    is DetailDialog.Archives -> ArchivesDialog(dialog, screen)
  }
}

/** The question of new tags: the ones typed so far as chips over the field that takes more. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AddTagsDialog(
  dialog: DetailDialog.AddTags,
  screen: GalleryDetailScreenInterface,
  labels: DialogLabels,
) {
  val tags = remember { mutableStateListOf<String>() }
  val field = rememberDialogFieldState()
  fun take() {
    val typed = field.text.toString().trim()
    if (typed.isNotEmpty() && typed !in tags) tags.add(typed)
    field.clearText()
  }
  EhAlertDialog(
    onDismissRequest = screen::dismissDialog,
    onConfirm = {
      take()
      screen.tagsChosen(tags.toList())
    },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = dialog.title,
  ) {
    Column(Modifier.width(DialogContentWidth), verticalArrangement = Arrangement.spacedBy(8.dp)) {
      FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
      ) {
        for (tag in tags) {
          InputChip(
            selected = false,
            onClick = { tags.remove(tag) },
            label = { Text(tag) },
            trailingIcon = { Icon(Icons.Default.Close, contentDescription = null) },
          )
        }
      }
      OutlinedTextField(
        state = field,
        modifier = Modifier.fillMaxWidth().testTag(ADD_TAG_FIELD_TAG),
        label = { Text(dialog.hint) },
        lineLimits = TextFieldLineLimits.SingleLine,
        trailingIcon = {
          IconButton(onClick = ::take, modifier = Modifier.testTag(ADD_TAG_BUTTON_TAG)) {
            Icon(Icons.Default.Add, contentDescription = null)
          }
        },
      )
    }
  }
}

/** The stars to set and the word for them. */
@Composable
private fun RatingDialog(
  dialog: DetailDialog.Rating,
  screen: GalleryDetailScreenInterface,
  labels: DialogLabels,
) {
  var stars by remember(dialog) { mutableFloatStateOf(dialog.initial) }
  EhAlertDialog(
    onDismissRequest = screen::dismissDialog,
    onConfirm = { screen.ratingChosen(stars) },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = dialog.title,
  ) {
    Column(Modifier.width(DialogContentWidth), horizontalAlignment = Alignment.CenterHorizontally) {
      Text(
        dialog.texts.getOrElse((stars * 2).roundToInt().coerceIn(0, HALF_STARS)) { "" },
        style = MaterialTheme.typography.bodyLarge,
      )
      RatingInput(
        stars,
        // A rating is at least half a star.
        onRatingChange = { stars = it.coerceAtLeast(0.5f) },
        modifier = Modifier.padding(top = 16.dp).testTag(RATING_INPUT_TAG),
      )
    }
  }
}

/** The facts of the gallery, each row copied or opened when tapped. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun InfoSheet(dialog: DetailDialog.Info, screen: GalleryDetailScreenInterface) {
  EhBottomSheet(onDismissRequest = screen::dismissDialog) {
    Text(
      dialog.title,
      Modifier.fillMaxWidth().padding(bottom = 8.dp),
      textAlign = TextAlign.Center,
      style = MaterialTheme.typography.titleLarge,
    )
    Column(Modifier.verticalScroll(rememberScrollState())) {
      dialog.rows.forEachIndexed { index, row ->
        Row(
          Modifier.fillMaxWidth()
            .clickable {
              when (row.action) {
                InfoAction.COPY -> screen.copy(row.value)
                InfoAction.COPY_LINK -> screen.copyLink(row.value)
                InfoAction.OPEN -> screen.commentLink(row.value)
              }
            }
            .padding(horizontal = 24.dp, vertical = 8.dp)
            .testTag(infoRowTag(index))
        ) {
          Text(row.key, Modifier.width(90.dp), style = MaterialTheme.typography.bodyMedium)
          Text(row.value, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        }
      }
    }
  }
}

/** The torrents of the gallery; an outdated one has its date in the error color. */
@Composable
private fun TorrentsDialog(dialog: DetailDialog.Torrents, screen: GalleryDetailScreenInterface) {
  EhDialogFrame(onDismissRequest = screen::dismissDialog, respectDefaultWidth = false) {
    Column(Modifier.padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
      Text(dialog.title, style = MaterialTheme.typography.headlineSmall)
      Column(
        Modifier.verticalScroll(rememberScrollState()).padding(vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
      ) {
        dialog.rows.forEachIndexed { index, row ->
          TorrentItem(
            row,
            Modifier.clickable { screen.pickTorrent(index.toUInt()) }.testTag(torrentTag(index)),
          )
        }
      }
    }
  }
}

/** The name of a torrent over its date, uploader, size and counts. */
@Composable
private fun TorrentItem(row: TorrentRow, modifier: Modifier = Modifier) {
  val style = MaterialTheme.typography.labelLarge
  Column(modifier.minimumInteractiveComponentSize().padding(horizontal = 8.dp)) {
    Text(
      row.name,
      Modifier.basicMarquee(spacing = MarqueeSpacing(16.dp), velocity = 60.dp),
      color = MaterialTheme.colorScheme.primary,
    )
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
      Text(
        row.posted,
        Modifier.weight(2.5f),
        color = if (row.outdated) MaterialTheme.colorScheme.error else Color.Unspecified,
        style = style,
      )
      Text(
        row.uploader,
        Modifier.weight(2.5f),
        overflow = TextOverflow.Ellipsis,
        maxLines = 1,
        style = style,
      )
      Text(row.size, Modifier.weight(2f), textAlign = TextAlign.End, style = style)
      Text(row.stats, Modifier.weight(3f), textAlign = TextAlign.End, style = style)
    }
  }
}

/** The funds of the account and the archive options, the ones of the site then the H@H ones. */
@Composable
private fun ArchivesDialog(dialog: DetailDialog.Archives, screen: GalleryDetailScreenInterface) {
  EhDialogFrame(onDismissRequest = screen::dismissDialog) {
    Column(
      Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 16.dp),
      verticalArrangement = Arrangement.spacedBy(8.dp),
      horizontalAlignment = Alignment.CenterHorizontally,
    ) {
      if (dialog.funds.isNotEmpty()) {
        Text(dialog.fundsTitle, textAlign = TextAlign.Center)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
          for (fund in dialog.funds) {
            Row(
              Modifier.weight(1f),
              horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
              verticalAlignment = Alignment.CenterVertically,
            ) {
              Badge(containerColor = MaterialTheme.colorScheme.primaryContainer) { Text(fund.kind) }
              Text(fund.amount, style = MaterialTheme.typography.labelLarge)
            }
          }
        }
      }
      ArchiveRows(dialog.regular, screen)
      if (dialog.hath.isNotEmpty()) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
          HorizontalDivider(Modifier.padding(vertical = 8.dp))
          Text("H@H")
        }
        ArchiveRows(dialog.hath, screen)
      }
    }
  }
}

/** The archive options in two columns: the cost, the button of the option, the size. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ArchiveRows(items: List<ArchiveItem>, screen: GalleryDetailScreenInterface) {
  val style = MaterialTheme.typography.labelMedium
  for (pair in items.chunked(2)) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      for (item in pair) {
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
          Text(item.cost, style = style)
          Button(
            onClick = { screen.pickArchive(item.source) },
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier.width(100.dp).testTag(archiveTag(item.source.toInt())),
          ) {
            Text(item.name)
          }
          Text(item.size, style = style)
        }
      }
      if (pair.size == 1) Box(Modifier.weight(1f)) {}
    }
  }
}
