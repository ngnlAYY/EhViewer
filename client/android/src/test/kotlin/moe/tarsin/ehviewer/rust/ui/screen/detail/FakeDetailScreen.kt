package moe.tarsin.ehviewer.rust.ui.screen.detail

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.FakeEntryUpdate
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryDetailScreenInterface
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.TagAction
import uniffi.ehviewer.TagMenuRow

internal class FakeDetailScreen(initial: DetailSnapshot? = null) : GalleryDetailScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var menu: List<TagMenuRow> = emptyList()
  var prefetched = emptyList<PreviewKey>()

  val update = FakeEntryUpdate(calls)

  val view: EntryView<GalleryDetailScreenInterface, DetailSnapshot> = viewOf(this, state)

  val actions: EntryActionsInterface =
    object : EntryActionsInterface {
      override fun pick(action: GalleryAction) = call("pick:${action.name}")

      override fun pickDownloadLabel(row: UInt, remember: Boolean) =
        call("pickDownloadLabel:$row:$remember")

      override fun pickFavoriteSlot(row: UInt, note: String) = call("pickFavoriteSlot:$row:$note")

      override fun confirmRemove(files: Boolean) = call("confirmRemove:$files")

      override fun pickMoveLabel(row: UInt) = call("pickMoveLabel:$row")

      override fun answerReplacement(delete: Boolean) = call("answerReplacement:$delete")

      override fun dismiss() = call("dismissSheet")

      override fun dismissNotice() {
        call("dismissSheetNotice")
        state.value = state.value?.let { it.copy(actions = it.actions.copy(notice = null)) }
      }
    }

  override fun snapshot(held: ULong): DetailSnapshot? = state.value

  private fun call(name: String) {
    calls += name
  }

  override fun prefetch(index: UInt): List<PreviewKey> {
    call("prefetch:$index")
    return prefetched
  }

  override fun previewsInView(first: Int, last: Int) = call("previewsInView:$first:$last")

  override fun previewShown(position: Int) = call("previewShown:$position")

  override fun retryPreviews() = call("retryPreviews")

  override fun openPreview(position: Int) = call("openPreview:$position")

  override fun share() = call("share")

  override fun addTag() = call("addTag")

  override fun tagsChosen(tags: List<String>) = call("tagsChosen:${tags.joinToString(",")}")

  override fun refresh() = call("refresh")

  override fun clearCache() = call("clearCache")

  override fun openBrowser() = call("openBrowser")

  override fun exportArchive() = call("exportArchive")

  override fun retry() = call("retry")

  override fun confirm() = call("confirm")

  override fun readFromAnswered(read: Boolean) = call("readFromAnswered:$read")

  override fun dismissDialog() = call("dismissDialog")

  override fun dismissNotice() {
    call("dismissNotice")
    state.value = state.value?.copy(notice = null)
  }

  override fun read() = call("read")

  override fun download() = call("download")

  override fun category() = call("category")

  override fun uploader() = call("uploader")

  override fun blockUploader() = call("blockUploader")

  override fun info() = call("info")

  override fun rate() = call("rate")

  override fun ratingChosen(stars: Float) = call("ratingChosen:$stars")

  override fun newerVersion(index: UInt) = call("newerVersion:$index")

  override fun openUpdate() = call("openUpdate")

  override fun favorite() = call("favorite")

  override fun similar() = call("similar")

  override fun archives() = call("archives")

  override fun pickArchive(source: UInt) = call("pickArchive:$source")

  override fun torrents() = call("torrents")

  override fun pickTorrent(index: UInt) = call("pickTorrent:$index")

  override fun comments() = call("comments")

  override fun commentLink(url: String) = call("commentLink:$url")

  override fun tagTapped(tag: String) = call("tagTapped:$tag")

  override fun tagMenu(tag: String): List<TagMenuRow> = menu

  override fun pickTagAction(tag: String, action: TagAction) =
    call("pickTagAction:$tag:${action.name}")

  override fun copy(text: String) = call("copy:$text")

  override fun copyLink(url: String) = call("copyLink:$url")
}
