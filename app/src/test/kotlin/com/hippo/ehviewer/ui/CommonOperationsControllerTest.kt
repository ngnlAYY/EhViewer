package com.hippo.ehviewer.ui

import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.model.GalleryInfo.Companion.NOT_FAVORITED
import com.hippo.ehviewer.bridge.screen.CommonOperationsScreenWire
import com.hippo.ehviewer.bridge.updater.UpdaterHostLibrary
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking

/**
 * [CommonOperations] against Rust's recorded answers; `eh_domain::entry_actions`, which decides the
 * label and the favourite slot, runs in the host library.
 */
class CommonOperationsControllerTest {
  init {
    UpdaterHostLibrary.load()
  }

  private val steps = mutableListOf<String>()

  private val listed = BaseGalleryInfo(gid = 1, token = "aaaaaaaaaa", title = "Listed")
  private val fresh = BaseGalleryInfo(gid = 2, token = "bbbbbbbbbb", title = "Fresh")

  private val downloads = mutableMapOf(1L to DownloadInfo(listed.asEntity(), null))

  /** The action the menu picks; null dismisses it. */
  private var action: GalleryAction? = GalleryAction.READ

  private var asks = false
  private var hasDefault = false
  private var default: String? = null
  private var labels = emptyList<String>()

  /** The label picked and whether to remember it; null dismisses the dialog. */
  private var labelPick: Pair<String?, Boolean>? = "Label B" to true

  private var signedIn = false
  private var defaultSlot = NOT_FAVORITED
  private var localFavourite = false

  /** The row and note the chooser picks; null dismisses it. */
  private var slotPick: Pair<Int, String>? = 0 to "Picked note"
  private var applyFails = false

  /** Whether the removal's box is checked; null cancels the dialog. */
  private var removeFiles: Boolean? = true

  /** The label the move picks. */
  private var moveTo: String? = "Label A"

  private val recorder =
    object : CommonOperationsSteps {
      override fun isDownloaded(info: GalleryInfo) = info.gid in downloads

      override suspend fun pickAction(
        info: BaseGalleryInfo,
        actions: List<GalleryAction>,
      ): GalleryAction {
        steps += "pick ${info.gid} $actions"
        return action ?: throw CancellationException("Dismissed")
      }

      override suspend fun recordVisit(info: BaseGalleryInfo) {
        steps += "visit ${info.gid}"
      }

      override fun openReader(info: BaseGalleryInfo) {
        steps += "reader ${info.gid}"
      }

      override fun say(message: OperationsMessage) {
        steps += "say $message"
      }

      override val asksNotifications
        get() = asks

      override suspend fun askNotifications() {
        steps += "notifications"
      }

      override fun isListed(info: BaseGalleryInfo) = info.gid in downloads

      override fun resume(infos: List<BaseGalleryInfo>) {
        steps += "resume ${infos.map { it.gid }}"
      }

      override val hasDefaultLabel
        get() = hasDefault

      override val defaultLabel
        get() = default

      override fun hasLabel(label: String) = label in labels

      override val hasNoLabels
        get() = labels.isEmpty()

      override fun start(info: BaseGalleryInfo, label: String?) {
        steps += "start ${info.gid} $label"
      }

      override suspend fun askLabel(): Pair<String?, Boolean> {
        steps += "ask label"
        return labelPick ?: throw CancellationException("Dismissed")
      }

      override fun rememberLabel(label: String?) {
        steps += "remember $label"
      }

      override fun forgetLabel() {
        steps += "forget label"
      }

      override suspend fun isLocalFavourite(info: GalleryInfo) = localFavourite

      override val signedIn
        get() = this@CommonOperationsControllerTest.signedIn

      override val defaultSlot
        get() = this@CommonOperationsControllerTest.defaultSlot

      override suspend fun fetchNote(info: GalleryInfo) {
        steps += "note ${info.gid}"
        info.favoriteNote = "Saved note"
      }

      override suspend fun askSlot(
        info: GalleryInfo,
        removeRow: Boolean,
        localFavourite: Boolean,
      ): Pair<Int, String> {
        steps += "ask slot $removeRow $localFavourite ${info.favoriteNote}"
        return slotPick ?: throw CancellationException("Dismissed")
      }

      override suspend fun applyFavourite(
        info: GalleryInfo,
        slot: Int,
        localFavourite: Boolean,
        note: String,
      ): Boolean {
        steps += "apply ${info.gid} $slot $localFavourite $note"
        if (applyFails) throw IOException("Offline")
        return slot != NOT_FAVORITED
      }

      override suspend fun confirmRemove(info: GalleryInfo): Boolean {
        steps += "confirm ${info.gid}"
        return removeFiles ?: throw CancellationException("Dismissed")
      }

      override suspend fun confirmRemoveAll(count: Int): Boolean {
        steps += "confirm all $count"
        return removeFiles ?: throw CancellationException("Dismissed")
      }

      override fun rememberRemoveFiles(remove: Boolean) {
        steps += "files $remove"
      }

      override suspend fun deleteDownload(info: GalleryInfo, files: Boolean) {
        steps += "delete ${info.gid} $files"
      }

      override suspend fun deleteRange(list: Collection<DownloadInfo>) {
        steps += "delete range ${list.map { it.gid }}"
      }

      override suspend fun deleteFiles(list: Collection<DownloadInfo>) {
        steps += "delete files ${list.map { it.gid }}"
      }

      override suspend fun pickLabel(): String? {
        steps += "pick label"
        return moveTo
      }

      override fun downloadOf(info: GalleryInfo) = downloads[info.gid]

      override suspend fun changeLabel(list: Collection<DownloadInfo>, label: String?) {
        steps += "label ${list.map { it.gid }} $label"
      }
    }

  private val operations = CommonOperations(recorder, CommonOperationsScreenWire::nativeCall)

  @Test
  fun aLongPressOffersTheGallerysActionsAndReadingRecordsTheVisit() = runBlocking {
    operations.galleryAction(fresh)
    assertEquals(
      listOf("pick 2 [READ, DOWNLOAD, FAVOURITE]", "visit 2", "reader 2"),
      steps,
    )
  }

  @Test
  fun aDownloadedFavouriteOffersItsRemovalsAndTheMove() = runBlocking {
    action = GalleryAction.DELETE
    operations.galleryAction(BaseGalleryInfo(gid = 1, favoriteSlot = -1))
    assertEquals(
      listOf(
        "pick 1 [READ, DELETE, UNFAVOURITE, MOVE]",
        "confirm 1",
        "files true",
        "delete 1 true",
      ),
      steps,
    )
  }

  @Test
  fun aDismissedMenuRunsNothing() {
    action = null
    assertFailsWith<CancellationException> { runBlocking { operations.galleryAction(fresh) } }
    assertEquals(listOf("pick 2 [READ, DOWNLOAD, FAVOURITE]"), steps)
  }

  @Test
  fun addingFromTheMenuSaysWhetherItWorked() = runBlocking {
    action = GalleryAction.FAVOURITE
    operations.galleryAction(fresh)
    applyFails = true
    operations.galleryAction(fresh)
    assertEquals(
      listOf(
        "pick 2 [READ, DOWNLOAD, FAVOURITE]",
        "apply 2 -1 false ",
        "say FAVOURITED",
        "pick 2 [READ, DOWNLOAD, FAVOURITE]",
        "apply 2 -1 false ",
        "say FAVOURITE_FAILED",
      ),
      steps,
    )
  }

  @Test
  fun removingFromTheMenuSaysWhetherItWorked() = runBlocking {
    action = GalleryAction.UNFAVOURITE
    localFavourite = true
    val favourite = BaseGalleryInfo(gid = 2, favoriteSlot = -1)
    operations.galleryAction(favourite)
    applyFails = true
    operations.galleryAction(favourite)
    assertEquals(
      listOf(
        "pick 2 [READ, DOWNLOAD, UNFAVOURITE]",
        "apply 2 -2 true ",
        "say UNFAVOURITED",
        "pick 2 [READ, DOWNLOAD, UNFAVOURITE]",
        "apply 2 -2 true ",
        "say UNFAVOURITE_FAILED",
      ),
      steps,
    )
  }

  @Test
  fun aDismissedChooserFromTheMenuSaysNothing() {
    action = GalleryAction.FAVOURITE
    signedIn = true
    slotPick = null
    assertFailsWith<CancellationException> { runBlocking { operations.galleryAction(fresh) } }
    assertEquals(listOf("pick 2 [READ, DOWNLOAD, FAVOURITE]", "ask slot false false null"), steps)
  }

  @Test
  fun theMenuDownloadsAndMovesThroughTheirSteps() = runBlocking {
    action = GalleryAction.DOWNLOAD
    operations.galleryAction(fresh)
    action = GalleryAction.MOVE
    operations.galleryAction(listed)
    assertEquals(
      listOf(
        "pick 2 [READ, DOWNLOAD, FAVOURITE]",
        "start 2 null",
        "say ADDED",
        "pick 1 [READ, DELETE, FAVOURITE, MOVE]",
        "pick label",
        "label [1] Label A",
      ),
      steps,
    )
  }

  @Test
  fun aDownloadAsksForNotificationsThenResumesTheListed() = runBlocking {
    asks = true
    operations.download(false, listOf(fresh, listed))
    assertEquals(listOf("notifications", "resume [1]", "start 2 null", "say ADDED"), steps)
  }

  @Test
  fun listedDownloadsAloneOnlyResume() = runBlocking {
    labels = listOf("Label A")
    operations.download(false, listOf(listed))
    operations.download(false, emptyList())
    assertEquals(listOf("resume [1]", "say ADDED", "say ADDED"), steps)
  }

  @Test
  fun aUsableDefaultLabelStartsWithoutAsking() = runBlocking {
    labels = listOf("Label A", "Label B")
    hasDefault = true
    default = "Label A"
    operations.download(false, listOf(fresh))
    // The default list counts as a usable default.
    default = null
    operations.download(false, listOf(fresh))
    assertEquals(listOf("start 2 Label A", "say ADDED", "start 2 null", "say ADDED"), steps)
  }

  @Test
  fun aForcedDownloadStartsWithoutALabel() = runBlocking {
    labels = listOf("Label A")
    hasDefault = true
    default = "Label A"
    operations.download(true, listOf(fresh))
    assertEquals(listOf("start 2 null", "say ADDED"), steps)
  }

  @Test
  fun aPickedLabelIsRememberedOrForgotten() = runBlocking {
    labels = listOf("Label A", "Label B")
    hasDefault = true
    default = "Gone"
    operations.download(false, listOf(fresh))
    labelPick = null to false
    operations.download(false, listOf(fresh))
    assertEquals(
      listOf(
        "ask label",
        "start 2 Label B",
        "remember Label B",
        "say ADDED",
        "ask label",
        "start 2 null",
        "forget label",
        "say ADDED",
      ),
      steps,
    )
  }

  @Test
  fun aDismissedLabelDialogStartsNothing() {
    labels = listOf("Label A")
    labelPick = null
    assertFailsWith<CancellationException> {
      runBlocking { operations.download(false, listOf(fresh, listed)) }
    }
    assertEquals(listOf("resume [1]", "ask label"), steps)
  }

  @Test
  fun theChooserLoadsACloudNoteThenAppliesThePick() = runBlocking {
    signedIn = true
    val cloud = BaseGalleryInfo(gid = 3, favoriteSlot = 2)
    // The chooser's first row removes the favourite.
    assertFalse(operations.favourite(cloud))
    slotPick = 4 to "Picked note"
    assertTrue(operations.favourite(cloud))
    assertEquals(
      listOf(
        "note 3",
        "ask slot true false Saved note",
        "apply 3 -2 false Picked note",
        "ask slot true false Saved note",
        "apply 3 2 false Picked note",
      ),
      steps,
    )
  }

  @Test
  fun aDecidedSlotAppliesWithoutAsking() = runBlocking {
    signedIn = true
    defaultSlot = 3
    assertTrue(operations.favourite(fresh))
    signedIn = false
    localFavourite = true
    assertTrue(operations.favourite(fresh))
    assertEquals(listOf("apply 2 3 false ", "apply 2 -1 true "), steps)
  }

  @Test
  fun aRemovalRemembersTheBoxThenRemoves() = runBlocking {
    val both = listOf(downloads.getValue(1), DownloadInfo(fresh.asEntity(), null))
    operations.removeAll(both)
    removeFiles = false
    operations.removeAll(both)
    operations.remove(listed)
    assertEquals(
      listOf(
        "confirm all 2",
        "files true",
        "delete range [1, 2]",
        "delete files [1, 2]",
        "confirm all 2",
        "files false",
        "delete range [1, 2]",
        "confirm 1",
        "files false",
        "delete 1 false",
      ),
      steps,
    )
  }

  @Test
  fun aCancelledRemovalRemovesNothing() {
    removeFiles = null
    assertFailsWith<CancellationException> { runBlocking { operations.remove(listed) } }
    assertEquals(listOf("confirm 1"), steps)
  }

  @Test
  fun aMoveChangesOnlyListedDownloads() = runBlocking {
    operations.move(listed)
    operations.move(fresh)
    moveTo = null
    val both = listOf(downloads.getValue(1), DownloadInfo(fresh.asEntity(), null))
    assertEquals(null, operations.moveAll(both))
    assertEquals(
      listOf(
        "pick label",
        "label [1] Label A",
        "pick label",
        "pick label",
        "label [1, 2] null",
      ),
      steps,
    )
  }
}
