package moe.tarsin.ehviewer.rust.ui.screen.detail

import kotlinx.coroutines.flow.Flow
import moe.tarsin.ehviewer.rust.ui.component.gallery.DownloadLabelSurface
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.TagAction
import uniffi.ehviewer.TagMenuRow

/** What the gallery detail screen reads of its entry and the inputs it sends. */
interface GalleryDetailSession : DownloadLabelSurface {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<DetailSnapshot?>

  /** The snapshot now. */
  fun current(): DetailSnapshot?

  /** The previews to warm the caches with while the preview at [index] shows. */
  fun prefetch(index: Int): List<PreviewKey>

  /** The preview at [position] shows. */
  fun previewShown(position: Int)

  /** The failed loading of the previews is asked again. */
  fun retryPreviews()

  /** The preview at [position] was tapped. */
  fun openPreview(position: Int)

  /** The share button. */
  fun share()

  /** The add tag button. */
  fun addTag()

  /** The dialog of new tags was confirmed with [tags]. */
  fun tagsChosen(tags: List<String>)

  /** The refresh action. */
  fun refresh()

  /** The clear cache action was chosen and, once asked, confirmed through [confirm]. */
  fun clearCache()

  /** The open in browser action. */
  fun openBrowser()

  /** The export archive action. */
  fun exportArchive()

  /** The error of the page was tapped. */
  fun retry()

  /** The shown question was confirmed. */
  fun confirm()

  /** The offer to continue reading was answered. */
  fun readFromAnswered(read: Boolean)

  /** The shown dialog was dismissed. */
  fun dismissDialog()

  /** The shown notice was seen. */
  fun dismissNotice()

  /** The message of the download was seen. */
  fun dismissSheetNotice()

  /** The read button. */
  fun read()

  /** The download button. */
  fun download()

  /** The category chip. */
  fun category()

  /** The uploader chip. */
  fun uploader()

  /** The uploader chip's icon: asks to block the uploader. */
  fun blockUploader()

  /** The card of facts: opens the details. */
  fun info()

  /** The rating was tapped. */
  fun rate()

  /** The rating dialog was confirmed with [stars]. */
  fun ratingChosen(stars: Float)

  /** The newer version at [index] was tapped. */
  fun newerVersion(index: Int)

  /** The favorite button. */
  fun favorite()

  /** The favorite slot at [row] was picked with [note]. */
  fun pickFavoriteSlot(row: Int, note: String)

  /** The removal of the favorite was confirmed. */
  fun confirmRemove(files: Boolean)

  /** The similar galleries button. */
  fun similar()

  /** The archive button. */
  fun archives()

  /** The archive source [source] was picked. */
  fun pickArchive(source: Int)

  /** The torrent button. */
  fun torrents()

  /** The torrent at [index] was picked. */
  fun pickTorrent(index: Int)

  /** The comments card was tapped. */
  fun comments()

  /** The link [url] of a previewed comment was tapped. */
  fun commentLink(url: String)

  /** The tag [tag] was tapped. */
  fun tagTapped(tag: String)

  /** The entries of the long-press menu of [tag]. */
  fun tagMenu(tag: String): List<TagMenuRow>

  /** The menu entry [action] of [tag] was picked. */
  fun pickTagAction(tag: String, action: TagAction)

  /** The text of an information row was copied. */
  fun copy(text: String)

  /** The gallery link [url] of an information row was copied. */
  fun copyLink(url: String)
}
