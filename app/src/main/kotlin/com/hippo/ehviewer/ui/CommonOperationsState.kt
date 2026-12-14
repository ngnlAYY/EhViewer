package com.hippo.ehviewer.ui

import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.model.GalleryInfo.Companion.NOT_FAVORITED
import com.hippo.ehviewer.bridge.download.downloadEntryChoice
import com.hippo.ehviewer.bridge.download.favoriteEntryChoice
import com.hippo.ehviewer.bridge.download.partitionDownloadEntries
import com.hippo.ehviewer.bridge.download.selectedFavoriteSlot
import com.hippo.ehviewer.bridge.screen.CommonOperationsCall
import com.hippo.ehviewer.bridge.screen.OperationsAction
import com.hippo.ehviewer.bridge.screen.OperationsEffect
import com.hippo.ehviewer.bridge.screen.OperationsRequest
import com.hippo.ehviewer.bridge.screen.nativeCommonOperations
import com.hippo.ehviewer.bridge.screen.planCommonOperations
import moe.tarsin.coroutines.runSuspendCatching

/** The actions the long-press menu offers. */
internal enum class GalleryAction {
  READ,
  DOWNLOAD,
  DELETE,
  FAVOURITE,
  UNFAVOURITE,
  MOVE,
}

/** What the shared gallery actions say when they end. */
internal enum class OperationsMessage {
  ADDED,
  FAVOURITED,
  FAVOURITE_FAILED,
  UNFAVOURITED,
  UNFAVOURITE_FAILED,
}

/**
 * What the shared gallery actions run on Android (ADR 0011: Rust decides, the platform runs). A
 * dismissed dialog cancels the step that showed it.
 */
internal interface CommonOperationsSteps {
  /** Whether [info] is in the download list, in any state. */
  fun isDownloaded(info: GalleryInfo): Boolean

  /** Shows [actions], titled with [info]; the one picked. */
  suspend fun pickAction(info: BaseGalleryInfo, actions: List<GalleryAction>): GalleryAction

  suspend fun recordVisit(info: BaseGalleryInfo)

  fun openReader(info: BaseGalleryInfo)

  fun say(message: OperationsMessage)

  /** Whether Android asks for the notification permission. */
  val asksNotifications: Boolean

  suspend fun askNotifications()

  /** Whether [info] is in the download list already. */
  fun isListed(info: BaseGalleryInfo): Boolean

  fun resume(infos: List<BaseGalleryInfo>)

  /** Whether a default label is set; [defaultLabel] is it, null for the default list. */
  val hasDefaultLabel: Boolean

  val defaultLabel: String?

  fun hasLabel(label: String): Boolean

  val hasNoLabels: Boolean

  fun start(info: BaseGalleryInfo, label: String?)

  /** Asks for a label: the one picked, null for the default list, and whether to remember it. */
  suspend fun askLabel(): Pair<String?, Boolean>

  fun rememberLabel(label: String?)

  fun forgetLabel()

  suspend fun isLocalFavourite(info: GalleryInfo): Boolean

  val signedIn: Boolean

  /** The category a favourite goes to without asking, or [NOT_FAVORITED] to ask. */
  val defaultSlot: Int

  /** Loads [info]'s note into it. */
  suspend fun fetchNote(info: GalleryInfo)

  /** Asks where to put [info]: the row picked, and the note. */
  suspend fun askSlot(
    info: GalleryInfo,
    removeRow: Boolean,
    localFavourite: Boolean,
  ): Pair<Int, String>

  /** Moves [info] to [slot] with [note]; whether it was added. */
  suspend fun applyFavourite(
    info: GalleryInfo,
    slot: Int,
    localFavourite: Boolean,
    note: String,
  ): Boolean

  /** Asks to remove [info]'s download; whether to delete the files too. */
  suspend fun confirmRemove(info: GalleryInfo): Boolean

  /** Asks to remove [count] downloads; whether to delete the files too. */
  suspend fun confirmRemoveAll(count: Int): Boolean

  fun rememberRemoveFiles(remove: Boolean)

  suspend fun deleteDownload(info: GalleryInfo, files: Boolean)

  suspend fun deleteRange(list: Collection<DownloadInfo>)

  suspend fun deleteFiles(list: Collection<DownloadInfo>)

  /** Asks for a label to move to: the one picked, null for the default list. */
  suspend fun pickLabel(): String?

  fun downloadOf(info: GalleryInfo): DownloadInfo?

  suspend fun changeLabel(list: Collection<DownloadInfo>, label: String?)
}

/** The downloads a removal or a move changes. */
private sealed interface Downloads {
  /** One gallery's. */
  class One(val info: GalleryInfo) : Downloads

  /** Several. */
  class Many(val list: Collection<DownloadInfo>) : Downloads
}

/**
 * The gallery actions every list shares. Their steps live in Rust
 * (`eh_domain::screen::common_operations`, ADR 0009); this runs the effects Rust asks for with
 * [steps], and reports what they found. `eh_domain::entry_actions` decides the label and the
 * favourite slot, as before.
 */
internal class CommonOperations(
  private val steps: CommonOperationsSteps,
  private val call: CommonOperationsCall = nativeCommonOperations,
) {
  private fun plan(request: OperationsRequest) = planCommonOperations(request, call)

  private fun unexpected(effect: OperationsEffect): Nothing =
    error("Unexpected common operations effect $effect")

  /** A long press on [info]: offers its actions and runs the one picked. */
  suspend fun galleryAction(info: BaseGalleryInfo) {
    val offered = mutableListOf<GalleryAction>()
    var picked: GalleryAction? = null
    val menu =
      OperationsRequest(
        action = OperationsAction.MENU_OPENED,
        downloaded = steps.isDownloaded(info),
        favorited = info.favoriteSlot != NOT_FAVORITED,
      )
    for (effect in plan(menu)) {
      when (effect) {
        OperationsEffect.OFFER_READ -> offered += GalleryAction.READ
        OperationsEffect.OFFER_DOWNLOAD -> offered += GalleryAction.DOWNLOAD
        OperationsEffect.OFFER_DELETE -> offered += GalleryAction.DELETE
        OperationsEffect.OFFER_FAVOURITE -> offered += GalleryAction.FAVOURITE
        OperationsEffect.OFFER_UNFAVOURITE -> offered += GalleryAction.UNFAVOURITE
        OperationsEffect.OFFER_MOVE -> offered += GalleryAction.MOVE
        OperationsEffect.PICK_ACTION -> picked = steps.pickAction(info, offered)
        else -> unexpected(effect)
      }
    }
    picked?.let { run(info, it) }
  }

  private suspend fun run(info: BaseGalleryInfo, picked: GalleryAction) {
    val action =
      when (picked) {
        GalleryAction.READ -> OperationsAction.READ_PICKED
        GalleryAction.DOWNLOAD -> OperationsAction.DOWNLOAD_PICKED
        GalleryAction.DELETE -> OperationsAction.DELETE_PICKED
        GalleryAction.FAVOURITE -> OperationsAction.FAVOURITE_PICKED
        GalleryAction.UNFAVOURITE -> OperationsAction.UNFAVOURITE_PICKED
        GalleryAction.MOVE -> OperationsAction.MOVE_PICKED
      }
    for (effect in plan(OperationsRequest(action = action))) {
      when (effect) {
        OperationsEffect.RECORD_VISIT -> steps.recordVisit(info)
        OperationsEffect.OPEN_READER -> steps.openReader(info)
        OperationsEffect.START_DOWNLOAD -> download(false, listOf(info))
        OperationsEffect.REMOVE_DOWNLOAD -> remove(info)
        OperationsEffect.ADD_FAVOURITE -> changeFavourite(adding = true) { favourite(info) }
        OperationsEffect.REMOVE_FAVOURITE ->
          changeFavourite(adding = false) {
            steps.applyFavourite(info, NOT_FAVORITED, steps.isLocalFavourite(info), "")
          }
        OperationsEffect.MOVE_DOWNLOAD -> move(info)
        else -> unexpected(effect)
      }
    }
  }

  /** Runs [change] and says whether it worked; a dismissed chooser says nothing. */
  private suspend fun changeFavourite(adding: Boolean, change: suspend () -> Unit) {
    val failed = runSuspendCatching { change() }.isFailure
    val request =
      OperationsRequest(
        action = OperationsAction.FAVOURITE_CHANGED,
        adding = adding,
        failed = failed,
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.SAY_FAVOURITED -> steps.say(OperationsMessage.FAVOURITED)
        OperationsEffect.SAY_FAVOURITE_FAILED -> steps.say(OperationsMessage.FAVOURITE_FAILED)
        OperationsEffect.SAY_UNFAVOURITED -> steps.say(OperationsMessage.UNFAVOURITED)
        OperationsEffect.SAY_UNFAVOURITE_FAILED -> steps.say(OperationsMessage.UNFAVOURITE_FAILED)
        else -> unexpected(effect)
      }
    }
  }

  /** Downloads [infos]: the listed ones resume and the new ones start in a label. */
  suspend fun download(force: Boolean, infos: List<BaseGalleryInfo>) {
    val request =
      OperationsRequest(
        action = OperationsAction.DOWNLOAD_REQUESTED,
        notifications = steps.asksNotifications,
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.ASK_NOTIFICATIONS -> steps.askNotifications()
        OperationsEffect.SORT_ENTRIES -> sort(force, infos)
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun sort(force: Boolean, infos: List<BaseGalleryInfo>) {
    val (listed, new) =
      partitionDownloadEntries(BooleanArray(infos.size) { steps.isListed(infos[it]) })
    val existing = listed.map(infos::get)
    val added = new.map(infos::get)
    val request =
      OperationsRequest(
        action = OperationsAction.ENTRIES_SORTED,
        existing = existing.isNotEmpty(),
        added = added.isNotEmpty(),
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.RESUME_EXISTING -> steps.resume(existing)
        OperationsEffect.CHECK_LABEL -> checkLabel(force, added)
        OperationsEffect.SAY_ADDED -> steps.say(OperationsMessage.ADDED)
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun checkLabel(force: Boolean, added: List<BaseGalleryInfo>) {
    val hasDefault = !force && steps.hasDefaultLabel
    val default = if (hasDefault) steps.defaultLabel else null
    val choice =
      downloadEntryChoice(
        force,
        hasDefault,
        default == null,
        default != null && steps.hasLabel(default),
        steps.hasNoLabels,
      )
    val request =
      OperationsRequest(
        action = OperationsAction.LABEL_CHECKED,
        direct = choice.direct,
        useDefault = choice.useDefault,
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.START_WITH_DEFAULT -> added.forEach { steps.start(it, default) }
        OperationsEffect.START_UNLABELLED -> added.forEach { steps.start(it, null) }
        OperationsEffect.ASK_LABEL -> askLabel(added)
        OperationsEffect.SAY_ADDED -> steps.say(OperationsMessage.ADDED)
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun askLabel(added: List<BaseGalleryInfo>) {
    val (label, remember) = steps.askLabel()
    val request = OperationsRequest(action = OperationsAction.LABEL_PICKED, remember = remember)
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.START_WITH_PICKED -> added.forEach { steps.start(it, label) }
        OperationsEffect.REMEMBER_LABEL -> steps.rememberLabel(label)
        OperationsEffect.FORGET_LABEL -> steps.forgetLabel()
        OperationsEffect.SAY_ADDED -> steps.say(OperationsMessage.ADDED)
        else -> unexpected(effect)
      }
    }
  }

  /** Adds [info] to the favourites, or moves or removes it; whether it was added. */
  suspend fun favourite(info: GalleryInfo): Boolean {
    val local = steps.isLocalFavourite(info)
    val signedIn = steps.signedIn
    val choice =
      favoriteEntryChoice(
        signedIn,
        info.favoriteSlot,
        if (signedIn) steps.defaultSlot else NOT_FAVORITED,
        info.favoriteNote == null,
      )
    var slot = NOT_FAVORITED
    var note = ""
    var added = false
    val request =
      OperationsRequest(
        action = OperationsAction.FAVOURITE_REQUESTED,
        chooser = choice.chooser,
        fetchNote = choice.fetchNote,
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.FETCH_NOTE -> steps.fetchNote(info)
        OperationsEffect.ASK_SLOT -> {
          val (row, picked) = steps.askSlot(info, choice.removeRow, local)
          slot = selectedFavoriteSlot(choice.removeRow, row)
          note = picked
        }
        OperationsEffect.APPLY_PICKED -> added = steps.applyFavourite(info, slot, local, note)
        OperationsEffect.APPLY_CHOSEN -> added = steps.applyFavourite(info, choice.slot, local, "")
        else -> unexpected(effect)
      }
    }
    return added
  }

  /** Removes [info]'s download once confirmed. */
  suspend fun remove(info: GalleryInfo) = removal(Downloads.One(info))

  /** Removes the downloads in [list] once confirmed. */
  suspend fun removeAll(list: Collection<DownloadInfo>) = removal(Downloads.Many(list))

  private suspend fun removal(downloads: Downloads) {
    for (effect in plan(OperationsRequest(action = OperationsAction.REMOVE_REQUESTED))) {
      when (effect) {
        OperationsEffect.CONFIRM_REMOVE ->
          confirmed(
            downloads,
            when (downloads) {
              is Downloads.One -> steps.confirmRemove(downloads.info)
              is Downloads.Many -> steps.confirmRemoveAll(downloads.list.size)
            },
          )
        else -> unexpected(effect)
      }
    }
  }

  private suspend fun confirmed(downloads: Downloads, files: Boolean) {
    val range = downloads is Downloads.Many
    val request =
      OperationsRequest(
        action = OperationsAction.REMOVAL_CONFIRMED,
        range = range,
        removeFiles = range && files,
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.REMEMBER_REMOVE_FILES -> steps.rememberRemoveFiles(files)
        OperationsEffect.DELETE_DOWNLOAD ->
          steps.deleteDownload((downloads as Downloads.One).info, files)
        OperationsEffect.DELETE_RANGE -> steps.deleteRange((downloads as Downloads.Many).list)
        OperationsEffect.DELETE_FILES -> steps.deleteFiles((downloads as Downloads.Many).list)
        else -> unexpected(effect)
      }
    }
  }

  /** Moves [info]'s download to the label picked. */
  suspend fun move(info: GalleryInfo) {
    moving(Downloads.One(info))
  }

  /** Moves the downloads in [list] to the label picked; the label. */
  suspend fun moveAll(list: Collection<DownloadInfo>): String? = moving(Downloads.Many(list))

  private suspend fun moving(downloads: Downloads): String? {
    var moved: String? = null
    for (effect in plan(OperationsRequest(action = OperationsAction.MOVE_REQUESTED))) {
      when (effect) {
        OperationsEffect.PICK_LABEL -> moved = chosen(downloads, steps.pickLabel())
        else -> unexpected(effect)
      }
    }
    return moved
  }

  private suspend fun chosen(downloads: Downloads, label: String?): String? {
    val list =
      when (downloads) {
        is Downloads.One -> listOfNotNull(steps.downloadOf(downloads.info))
        is Downloads.Many -> downloads.list
      }
    val range = downloads is Downloads.Many
    val request =
      OperationsRequest(
        action = OperationsAction.LABEL_CHOSEN,
        range = range,
        found = !range && list.isNotEmpty(),
      )
    for (effect in plan(request)) {
      when (effect) {
        OperationsEffect.CHANGE_LABEL -> steps.changeLabel(list, label)
        else -> unexpected(effect)
      }
    }
    return label
  }
}
