package moe.tarsin.ehviewer.rust.ui.screen.detail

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
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.ConfirmRemoveDialog
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhBottomSheet
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.gallery.FILES_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.FavoriteSlotDialog
import moe.tarsin.ehviewer.rust.ui.component.gallery.REMOVE_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.RatingInput
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ArchiveItem
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.InfoAction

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

private const val HALF_STARS = 10

/** The width of the content of a dialog that asks for input: the dialog is 328dp wide. */
private val DialogContentWidth = 280.dp

/** The dialog the detail page shows; its answers go to [session]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun GalleryDetailDialogs(
  dialog: DetailDialog,
  session: GalleryDetailSession,
  labels: DialogLabels,
) {
  when (dialog) {
    is DetailDialog.AddTags -> AddTagsDialog(dialog, session, labels)
    is DetailDialog.ConfirmClearCache ->
      EhAlertDialog(
        onDismissRequest = session::dismissDialog,
        onConfirm = session::confirm,
        confirmText = dialog.confirmText,
        dismissText = labels.dismiss,
        title = dialog.title,
      ) {
        Text(dialog.message)
      }
    is DetailDialog.DownloadFirst ->
      EhAlertDialog(
        onDismissRequest = session::dismissDialog,
        onConfirm = session::dismissDialog,
        confirmText = labels.confirm,
        dismissText = null,
      ) {
        Text(dialog.message)
      }
    is DetailDialog.ConfirmBlock ->
      EhAlertDialog(
        onDismissRequest = session::dismissDialog,
        onConfirm = session::confirm,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
      ) {
        Text(dialog.message)
      }
    is DetailDialog.Rating -> RatingDialog(dialog, session, labels)
    is DetailDialog.Info -> InfoSheet(dialog, session)
    is DetailDialog.Sheet ->
      when (val sheet = dialog.sheet) {
        is ActionSheet.FavoriteSlot ->
          FavoriteSlotDialog(sheet, session::pickFavoriteSlot, session::dismissDialog)
        is ActionSheet.ConfirmRemove ->
          ConfirmRemoveDialog(
            key = sheet,
            title = sheet.title,
            message = sheet.message,
            filesText = sheet.filesText,
            initialFiles = sheet.files,
            labels = labels,
            onConfirm = session::confirmRemove,
            onDismiss = session::dismissDialog,
            confirmTag = REMOVE_CONFIRM_TAG,
            filesTag = FILES_TAG,
          )
        else -> Unit
      }
    is DetailDialog.Torrents ->
      EhDialogFrame(onDismissRequest = session::dismissDialog) {
        Column(Modifier.padding(vertical = 24.dp)) {
          Text(
            dialog.title,
            Modifier.padding(horizontal = 24.dp),
            style = MaterialTheme.typography.headlineSmall,
          )
          Column(Modifier.padding(top = 16.dp).verticalScroll(rememberScrollState())) {
            dialog.rows.forEachIndexed { index, row ->
              Column(
                Modifier.fillMaxWidth()
                  .clickable { session.pickTorrent(index) }
                  .padding(horizontal = 24.dp, vertical = 8.dp)
                  .testTag(torrentTag(index))
              ) {
                Text(
                  row.name,
                  style = MaterialTheme.typography.bodyLarge,
                  textDecoration = if (row.outdated) TextDecoration.LineThrough else null,
                )
                Text(
                  listOf(row.posted, row.size, row.stats).joinToString("  "),
                  style = MaterialTheme.typography.bodySmall,
                )
                Text(row.uploader, style = MaterialTheme.typography.bodySmall)
              }
            }
          }
        }
      }
    is DetailDialog.Archives -> ArchivesDialog(dialog, session)
  }
}

/** The question of new tags: the ones typed so far as chips over the field that takes more. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AddTagsDialog(
  dialog: DetailDialog.AddTags,
  session: GalleryDetailSession,
  labels: DialogLabels,
) {
  val tags = remember { mutableStateListOf<String>() }
  val field = rememberTextFieldState()
  fun take() {
    val typed = field.text.toString().trim()
    if (typed.isNotEmpty() && typed !in tags) tags.add(typed)
    field.clearText()
  }
  EhAlertDialog(
    onDismissRequest = session::dismissDialog,
    onConfirm = {
      take()
      session.tagsChosen(tags.toList())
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
  session: GalleryDetailSession,
  labels: DialogLabels,
) {
  var stars by remember(dialog) { mutableFloatStateOf(dialog.initial) }
  EhAlertDialog(
    onDismissRequest = session::dismissDialog,
    onConfirm = { session.ratingChosen(stars) },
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
        onRatingChange = { stars = it },
        modifier = Modifier.padding(top = 16.dp).testTag(RATING_INPUT_TAG),
      )
    }
  }
}

/** The facts of the gallery, each row copied or opened when tapped. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun InfoSheet(dialog: DetailDialog.Info, session: GalleryDetailSession) {
  EhBottomSheet(onDismissRequest = session::dismissDialog) {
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
                InfoAction.COPY -> session.copy(row.value)
                InfoAction.COPY_LINK -> session.copyLink(row.value)
                InfoAction.OPEN -> session.commentLink(row.value)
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

/** The funds of the account and the archive options, the ones of the site then the H@H ones. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ArchivesDialog(dialog: DetailDialog.Archives, session: GalleryDetailSession) {
  EhDialogFrame(onDismissRequest = session::dismissDialog) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(24.dp)) {
      if (dialog.funds.isNotEmpty()) {
        Text(dialog.fundsTitle, style = MaterialTheme.typography.titleMedium)
        FlowRow(
          Modifier.padding(top = 8.dp, bottom = 16.dp),
          horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
          for (fund in dialog.funds) {
            Text("${fund.kind} ${fund.amount}", style = MaterialTheme.typography.bodyLarge)
          }
        }
      }
      ArchiveRows(dialog.regular, session)
      if (dialog.hath.isNotEmpty()) {
        Box(
          Modifier.fillMaxWidth().padding(vertical = 12.dp),
          contentAlignment = Alignment.Center,
        ) {
          HorizontalDivider()
          Text(
            "H@H",
            Modifier.padding(horizontal = 12.dp),
            style = MaterialTheme.typography.labelLarge,
          )
        }
        ArchiveRows(dialog.hath, session)
      }
    }
  }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ArchiveRows(items: List<ArchiveItem>, session: GalleryDetailSession) {
  for (pair in items.chunked(2)) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      for (item in pair) {
        Column(
          Modifier.weight(1f)
            .clickable { session.pickArchive(item.source.toInt()) }
            .padding(vertical = 8.dp)
            .testTag(archiveTag(item.source.toInt()))
        ) {
          Text(item.name, style = MaterialTheme.typography.bodyLarge)
          Text("${item.cost}  ${item.size}", style = MaterialTheme.typography.bodySmall)
        }
      }
      if (pair.size == 1) Box(Modifier.weight(1f)) {}
    }
  }
}
