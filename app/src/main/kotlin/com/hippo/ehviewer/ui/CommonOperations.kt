/*
 * Copyright 2016 Hippo Seven
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package com.hippo.ehviewer.ui

import android.Manifest
import android.content.Context
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.DriveFileMove
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.HeartBroken
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.files.delete
import com.ehviewer.core.files.exists
import com.ehviewer.core.files.isDirectory
import com.ehviewer.core.files.write
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.ui.component.LabeledCheckbox
import com.ehviewer.core.util.isAtLeastT
import com.ehviewer.core.util.mapToLongArray
import com.ehviewer.core.util.toEpochMillis
import com.ehviewer.core.util.toLocalDateTime
import com.ehviewer.core.util.withIOContext
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.download.selectedDownloadLabel
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.download.DownloadService
import com.hippo.ehviewer.download.downloadDir
import com.hippo.ehviewer.download.downloadLocation
import com.hippo.ehviewer.download.tempDownloadDir
import com.hippo.ehviewer.ui.destinations.ReaderScreenDestination
import com.hippo.ehviewer.ui.reader.ReaderScreenArgs
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.awaitResult
import com.hippo.ehviewer.ui.tools.awaitSelectDate
import com.hippo.ehviewer.ui.tools.awaitSelectItem
import com.hippo.ehviewer.ui.tools.awaitSelectItemWithCheckBox
import com.hippo.ehviewer.ui.tools.awaitSelectItemWithIcon
import com.hippo.ehviewer.ui.tools.awaitSelectItemWithIconAndTextField
import com.hippo.ehviewer.util.FavouriteStatusRouter
import com.hippo.ehviewer.util.bgWork
import com.hippo.ehviewer.util.requestPermission
import com.hippo.ehviewer.util.restartApplication
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlin.time.Clock
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlinx.datetime.minus
import kotlinx.datetime.todayIn
import moe.tarsin.tip
import okio.Path
import splitties.init.appCtx

private fun removeNoMediaFile(downloadDir: Path) {
  (downloadDir / ".nomedia").delete()
}

private fun ensureNoMediaFile(downloadDir: Path) {
  (downloadDir / ".nomedia").apply { if (!exists()) write {} }
}

private val lck = Mutex()

suspend fun keepNoMediaFileStatus(
  downloadDir: Path = downloadLocation,
  mediaScan: Boolean = Settings.mediaScan.value,
) {
  if (downloadDir.isDirectory) {
    lck.withLock {
      if (mediaScan) {
        removeNoMediaFile(downloadDir)
      } else {
        ensureNoMediaFile(downloadDir)
      }
    }
  }
}

fun getFavoriteIcon(favorited: Boolean) =
  if (favorited) Icons.Default.Favorite else Icons.Default.FavoriteBorder

context(dialogs: DialogState, activity: MainActivity)
suspend fun startDownload(forceDefault: Boolean, vararg galleryInfos: BaseGalleryInfo) =
  operations(activity).download(forceDefault, galleryInfos.asList())

context(dialogs: DialogState)
suspend fun modifyFavorites(galleryInfo: GalleryInfo): Boolean = operations().favourite(galleryInfo)

private suspend fun doModifyFavorites(
  galleryInfo: GalleryInfo,
  slot: Int,
  localFavorited: Boolean,
  note: String,
) =
  with(galleryInfo) {
    val request =
      com.hippo.ehviewer.bridge.LocalFavoriteMutationRequest(
        version = com.hippo.ehviewer.bridge.LIBRARY_RULE_API_VERSION,
        requestedSlot = slot,
        currentSlot = favoriteSlot,
        localFavorited = localFavorited,
      )
    val plan = com.hippo.ehviewer.bridge.resolveLocalFavoriteMutation(request)
    when (plan.action) {
      com.hippo.ehviewer.bridge.LocalFavoriteAction.REMOVE_CLOUD -> {
        EhEngine.modifyFavorites(gid, token)
        favoriteName = null
        favoriteNote = null
      }
      com.hippo.ehviewer.bridge.LocalFavoriteAction.REMOVE_LOCAL ->
        EhDB.removeLocalFavorites(galleryInfo)
      com.hippo.ehviewer.bridge.LocalFavoriteAction.ADD_LOCAL -> EhDB.putLocalFavorites(galleryInfo)
      com.hippo.ehviewer.bridge.LocalFavoriteAction.SET_CLOUD -> {
        val cloudSlot = requireNotNull(plan.cloudSlot)
        EhEngine.modifyFavorites(gid, token, cloudSlot, note)
        favoriteName = Settings.favCat[cloudSlot]
        favoriteNote = note
      }
    }
    favoriteSlot = plan.nextFavoriteSlot
    FavouriteStatusRouter.notify(galleryInfo)
    plan.added
  }

context(_: DestinationsNavigator)
fun navToReader(info: BaseGalleryInfo, page: Int = -1) =
  navToReader(ReaderScreenArgs.Gallery(info, page))

context(_: DestinationsNavigator)
fun navToReader(path: String) = navToReader(ReaderScreenArgs.Archive(path))

context(nav: DestinationsNavigator)
private fun navToReader(args: ReaderScreenArgs) =
  nav.navigate(ReaderScreenDestination(args)) { launchSingleTop = true }

context(dialogs: DialogState, activity: MainActivity, navigator: DestinationsNavigator)
suspend fun doGalleryInfoAction(info: BaseGalleryInfo) =
  operations(activity, navigator).galleryAction(info)

private const val MAX_FAVNOTE_CHAR = 200

context(dialogs: DialogState)
suspend fun confirmRemoveDownload(info: GalleryInfo) = operations().remove(info)

context(dialogs: DialogState)
suspend fun confirmRemoveDownloadRange(list: Collection<DownloadInfo>) =
  operations().removeAll(list)

context(dialogs: DialogState)
suspend fun showMoveDownloadLabel(info: GalleryInfo) = operations().move(info)

context(dialogs: DialogState)
suspend fun showMoveDownloadLabelList(list: Collection<DownloadInfo>): String? =
  operations().moveAll(list)

/** The shared gallery actions with this screen's dialogs, and its activity and navigator if any. */
context(dialogs: DialogState)
private fun operations(activity: MainActivity? = null, navigator: DestinationsNavigator? = null) =
  CommonOperations(PlatformOperations(dialogs, activity, navigator))

/** The menu's row for each action. */
private val GalleryAction.row
  get() =
    when (this) {
      GalleryAction.READ -> Icons.AutoMirrored.Default.MenuBook to R.string.read
      GalleryAction.DOWNLOAD -> Icons.Default.Download to R.string.download
      GalleryAction.DELETE -> Icons.Default.Delete to R.string.delete_downloads
      GalleryAction.FAVOURITE -> Icons.Default.Favorite to R.string.add_to_favourites
      GalleryAction.UNFAVOURITE -> Icons.Default.HeartBroken to R.string.remove_from_favourites
      GalleryAction.MOVE ->
        Icons.AutoMirrored.Default.DriveFileMove to R.string.download_move_dialog_title
    }

private val OperationsMessage.text
  get() =
    when (this) {
      OperationsMessage.ADDED -> R.string.added_to_download_list
      OperationsMessage.FAVOURITED -> R.string.add_to_favorite_success
      OperationsMessage.FAVOURITE_FAILED -> R.string.add_to_favorite_failure
      OperationsMessage.UNFAVOURITED -> R.string.remove_from_favorite_success
      OperationsMessage.UNFAVOURITE_FAILED -> R.string.remove_from_favorite_failure
    }

/** The labels a label dialog lists: the default list's name, then each label. */
private fun labelMenu() = buildList {
  add(appCtx.getString(R.string.default_download_label_name))
  DownloadManager.labelList.forEach { add(it.label) }
}

/**
 * The shared gallery actions' steps on Android: [dialogs] shows the dialogs, [activity] says what
 * happened and starts the download service, and [navigator] opens the reader. A screen without an
 * activity or a navigator starts no step that needs one.
 */
private class PlatformOperations(
  private val dialogs: DialogState,
  private val activity: MainActivity?,
  private val navigator: DestinationsNavigator?,
) : CommonOperationsSteps {
  private val main
    get() = checkNotNull(activity) { "This step needs the activity" }

  override fun isDownloaded(info: GalleryInfo) =
    DownloadManager.getDownloadState(info.gid) != DownloadInfo.STATE_INVALID

  override suspend fun pickAction(info: BaseGalleryInfo, actions: List<GalleryAction>) =
    with(dialogs) {
      actions[awaitSelectItemWithIcon(actions.map { it.row }, EhUtils.getSuitableTitle(info))]
    }

  override suspend fun recordVisit(info: BaseGalleryInfo) = EhDB.putHistoryInfo(info)

  override fun openReader(info: BaseGalleryInfo) {
    with(checkNotNull(navigator) { "Reading needs the navigator" }) { navToReader(info) }
  }

  override fun say(message: OperationsMessage) = with(main) { tip(message.text) }

  override val asksNotifications
    get() = isAtLeastT

  override suspend fun askNotifications() {
    with(main) { requestPermission(Manifest.permission.POST_NOTIFICATIONS) }
  }

  override fun isListed(info: BaseGalleryInfo) = DownloadManager.containDownloadInfo(info.gid)

  override fun resume(infos: List<BaseGalleryInfo>) =
    with(main) { DownloadService.startRangeDownload(infos.mapToLongArray(GalleryInfo::gid)) }

  override val hasDefaultLabel
    get() = Settings.hasDefaultDownloadLabel

  override val defaultLabel
    get() = Settings.defaultDownloadLabel

  override fun hasLabel(label: String) = DownloadManager.containLabel(label)

  override val hasNoLabels
    get() = DownloadManager.labelList.isEmpty()

  override fun start(info: BaseGalleryInfo, label: String?) =
    with(main) { DownloadService.startDownload(info, label) }

  override suspend fun askLabel(): Pair<String?, Boolean> {
    val items = labelMenu()
    val (selected, checked) =
      with(dialogs) {
        awaitSelectItemWithCheckBox(
          items,
          title = R.string.download,
          checkBoxText = R.string.remember_download_label,
        )
      }
    return selectedDownloadLabel(items, selected)?.takeIf { DownloadManager.containLabel(it) } to
      checked
  }

  override fun rememberLabel(label: String?) {
    Settings.hasDefaultDownloadLabel = true
    Settings.defaultDownloadLabel = label
  }

  override fun forgetLabel() {
    Settings.hasDefaultDownloadLabel = false
  }

  override suspend fun isLocalFavourite(info: GalleryInfo) = EhDB.containLocalFavorites(info.gid)

  override val signedIn
    get() = Settings.hasSignedIn.value

  override val defaultSlot
    get() = Settings.defaultFavSlot.value

  override suspend fun fetchNote(info: GalleryInfo) {
    info.favoriteNote = with(dialogs) { bgWork { EhEngine.getFavoriteNote(info.gid, info.token) } }
  }

  override suspend fun askSlot(
    info: GalleryInfo,
    removeRow: Boolean,
    localFavourite: Boolean,
  ): Pair<Int, String> {
    val localFav = getFavoriteIcon(localFavourite) to appCtx.getString(R.string.local_favorites)
    val cloudFav =
      Settings.favCat.mapIndexed { index, name ->
        getFavoriteIcon(info.favoriteSlot == index) to name
      }
    val items = buildList {
      if (removeRow) {
        add(Icons.Default.HeartBroken to appCtx.getString(R.string.remove_from_favourites))
      }
      add(localFav)
      addAll(cloudFav)
    }
    return with(dialogs) {
      awaitSelectItemWithIconAndTextField(
        items,
        title = R.string.add_favorites_dialog_title,
        hint = R.string.favorite_note,
        initialNote = info.favoriteNote.orEmpty(),
        maxChar = MAX_FAVNOTE_CHAR,
      )
    }
  }

  override suspend fun applyFavourite(
    info: GalleryInfo,
    slot: Int,
    localFavourite: Boolean,
    note: String,
  ) = doModifyFavorites(info, slot, localFavourite, note)

  override suspend fun confirmRemove(info: GalleryInfo) =
    with(dialogs) {
      awaitRemoveConfirmation(
        appCtx.getString(R.string.download_remove_dialog_message, EhUtils.getSuitableTitle(info))
      )
    }

  override suspend fun confirmRemoveAll(count: Int) =
    with(dialogs) {
      awaitRemoveConfirmation(appCtx.getString(R.string.download_remove_dialog_message_2, count))
    }

  override fun rememberRemoveFiles(remove: Boolean) {
    Settings.removeImageFiles = remove
  }

  override suspend fun deleteDownload(info: GalleryInfo, files: Boolean) = withIOContext {
    DownloadManager.deleteDownload(info.gid, files)
  }

  override suspend fun deleteRange(list: Collection<DownloadInfo>) = withIOContext {
    DownloadManager.deleteRangeDownload(list.mapToLongArray(DownloadInfo::gid))
  }

  override suspend fun deleteFiles(list: Collection<DownloadInfo>) = withIOContext {
    list.forEach { info ->
      info.downloadDir?.delete()
      info.tempDownloadDir?.delete()
      // Remove download path
      EhDB.removeDownloadDirname(info.gid)
    }
  }

  override suspend fun pickLabel(): String? {
    val labels = labelMenu()
    val selected = with(dialogs) { awaitSelectItem(labels, R.string.download_move_dialog_title) }
    return selectedDownloadLabel(labels, selected)
  }

  override fun downloadOf(info: GalleryInfo) = DownloadManager.getDownloadInfo(info.gid)

  override suspend fun changeLabel(list: Collection<DownloadInfo>, label: String?) =
    DownloadManager.changeLabel(list, label)
}

/**
 * Asks to remove downloads, with [text] and a box to delete their files too that starts as last
 * time; whether the box was checked.
 */
context(_: DialogState)
private suspend fun awaitRemoveConfirmation(text: String): Boolean =
  awaitResult(
    initial = Settings.removeImageFiles,
    title = R.string.download_remove_dialog_title,
  ) {
    Column {
      Text(
        text = text,
        style = MaterialTheme.typography.titleMedium,
      )
      Spacer(modifier = Modifier.height(16.dp))
      LabeledCheckbox(
        modifier = Modifier.fillMaxWidth(),
        checked = expectedValue,
        onCheckedChange = { expectedValue = it },
        label = stringResource(id = R.string.download_remove_dialog_check_text),
        indication = null,
      )
    }
  }

context(_: DialogState)
suspend fun awaitSelectDate(): String {
  val initial = LocalDate(2007, 3, 21)
  val yesterday = Clock.System.todayIn(TimeZone.UTC).minus(1, DateTimeUnit.DAY)
  val initialMillis = initial.toEpochMillis()
  val yesterdayMillis = yesterday.toEpochMillis()
  val dateRange = initialMillis..yesterdayMillis
  val dateMillis =
    awaitSelectDate(
      title = R.string.go_to,
      yearRange = initial.year..yesterday.year,
      selectableDates =
        object : SelectableDates {
          override fun isSelectableDate(utcTimeMillis: Long): Boolean = utcTimeMillis in dateRange
        },
    )
  return dateMillis.toLocalDateTime().date.toString()
}

context(_: Context, _: DialogState)
suspend fun showRestartDialog() {
  awaitConfirmationOrCancel {
    Text(stringResource(R.string.settings_restart))
  }
  restartApplication()
}
