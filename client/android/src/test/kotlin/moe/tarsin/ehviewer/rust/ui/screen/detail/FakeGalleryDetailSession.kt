package moe.tarsin.ehviewer.rust.ui.screen.detail

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.TagAction
import uniffi.ehviewer.TagMenuRow

/** A detail session whose snapshot a test sets; every input is recorded by name in [calls]. */
internal class FakeGalleryDetailSession(initial: DetailSnapshot? = null) : GalleryDetailSession {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var menu: List<TagMenuRow> = emptyList()
  var prefetched = emptyList<PreviewKey>()

  override val snapshots: Flow<DetailSnapshot?>
    get() = state

  override fun current(): DetailSnapshot? = state.value

  private fun call(name: String) {
    calls += name
  }

  override fun prefetch(index: Int): List<PreviewKey> {
    call("prefetch:$index")
    return prefetched
  }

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

  override fun pickDownloadLabel(row: Int, remember: Boolean) =
    call("pickDownloadLabel:$row:$remember")

  override fun dismissSheet() = call("dismissSheet")

  override fun dismissSheetNotice() {
    call("dismissSheetNotice")
    state.value = state.value?.let { it.copy(actions = it.actions.copy(notice = null)) }
  }

  override fun read() = call("read")

  override fun download() = call("download")

  override fun category() = call("category")

  override fun uploader() = call("uploader")

  override fun blockUploader() = call("blockUploader")

  override fun info() = call("info")

  override fun rate() = call("rate")

  override fun ratingChosen(stars: Float) = call("ratingChosen:$stars")

  override fun newerVersion(index: Int) = call("newerVersion:$index")

  override fun favorite() = call("favorite")

  override fun pickFavoriteSlot(row: Int, note: String) = call("pickFavoriteSlot:$row:$note")

  override fun confirmRemove(files: Boolean) = call("confirmRemove:$files")

  override fun similar() = call("similar")

  override fun archives() = call("archives")

  override fun pickArchive(source: Int) = call("pickArchive:$source")

  override fun torrents() = call("torrents")

  override fun pickTorrent(index: Int) = call("pickTorrent:$index")

  override fun comments() = call("comments")

  override fun commentLink(url: String) = call("commentLink:$url")

  override fun tagTapped(tag: String) = call("tagTapped:$tag")

  override fun tagMenu(tag: String): List<TagMenuRow> = menu

  override fun pickTagAction(tag: String, action: TagAction) =
    call("pickTagAction:$tag:${action.name}")

  override fun copy(text: String) = call("copy:$text")

  override fun copyLink(url: String) = call("copyLink:$url")
}
