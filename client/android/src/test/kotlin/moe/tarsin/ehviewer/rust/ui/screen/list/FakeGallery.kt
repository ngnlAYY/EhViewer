package moe.tarsin.ehviewer.rust.ui.screen.list

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.image.ImageLoadException
import moe.tarsin.ehviewer.rust.ui.image.ImageSource
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DecodedImage
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryItem
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListFooter
import uniffi.ehviewer.ListLayout
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.ThumbnailKey

/** The categories the fake galleries cycle through. */
private val Badges =
  listOf(
    CategoryColor(2, "DOUJINSHI", 0xFFF44336u),
    CategoryColor(4, "MANGA", 0xFFFF9800u),
    CategoryColor(8, "ARTISTCG", 0xFFFBC02Du),
    CategoryColor(16, "GAMECG", 0xFF4CAF50u),
  )

/** The key of the thumbnail of the fake gallery [index]. */
fun fakeKey(index: Int) = ThumbnailKey("https://thumbs.test/$index.png", index.toLong())

/**
 * The sizes that give the first [count] fake galleries pictures of the shapes they tell: an odd
 * gallery's is wide.
 */
fun fakeShapes(count: Int): Map<String, Pair<Int, Int>> =
  (1 until count step 2).associate { fakeKey(it).key to (60 to 50) }

/** The fake gallery [index]: every field is a function of it. */
fun fakeGallery(index: Int) =
  GalleryItem(
    gid = index.toLong(),
    title = "Gallery number $index with a title long enough to need two lines in the list",
    uploader = "uploader $index",
    disowned = index % 5 == 4,
    rating = 0.5f * (index % 10),
    badge = Badges[index % Badges.size],
    favorite = index % 3 == 0,
    favoriteText = if (index % 3 == 0) "Favorites $index" else null,
    downloaded = index % 4 == 0,
    language = if (index % 2 == 0) "EN" else null,
    pages = "${10 + index}P",
    badgePages = "${10 + index}",
    posted = "2026-11-${(index % 28 + 1).toString().padStart(2, '0')} 09:15",
    thumbnail = fakeKey(index),
    thumbnailRatio = if (index % 2 == 0) 0.67f else 1.2f,
  )

/** A snapshot of a list of [count] fake galleries in the detail mode, with every part settled. */
fun fakeList(
  count: Int = 12,
  grid: Boolean = false,
  body: ListBody = ListBody.Rows,
  footer: ListFooter = ListFooter.Nothing,
  fabs: List<ListFab> = listOf(ListFab.SHUFFLE, ListFab.REFRESH, ListFab.GO_TO, ListFab.LAST_PAGE),
) =
  GalleryListSnapshot(
    title = "Homepage",
    searchHint = "Search",
    layout = ListLayout(grid = grid, thumbColumns = 3u, wideColumns = true, thumbSize = 40u),
    body = body,
    footer = footer,
    items = List(count, ::fakeGallery),
    refreshing = false,
    pullOffered = true,
    scrollResets = 0uL,
    fabs = fabs,
    fabsHidden = false,
    fabsExpanded = false,
    dialog = null,
    toplists = null,
    actions = ActionsSnapshot(sheet = null, notice = null),
  )

/** A surface whose snapshot a test sets and whose inputs it records. */
class FakeSurface(initial: GalleryListSnapshot?) : GalleryListSurface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var prefetched: List<ThumbnailKey> = emptyList()

  override val snapshot: Flow<GalleryListSnapshot?>
    get() = state

  override fun prefetch(index: Int): List<ThumbnailKey> {
    calls += "prefetch:$index"
    return prefetched
  }

  override fun itemShown(index: Int) {
    calls += "shown:$index"
  }

  override fun retry() {
    calls += "retry"
  }

  override fun pull() {
    calls += "pull"
  }

  override fun openItem(index: Int) {
    calls += "open:$index"
  }

  override fun longPress(index: Int) {
    calls += "long:$index"
  }

  override fun pickToplist(keyword: String) {
    calls += "toplist:$keyword"
  }

  override fun fab(fab: ListFab) {
    calls += "fab:$fab"
  }

  override fun setFabsHidden(hidden: Boolean) {
    calls += "hidden:$hidden"
  }

  override fun setFabsExpanded(expanded: Boolean) {
    calls += "expanded:$expanded"
  }

  override fun submitPage(input: String) {
    calls += "page:$input"
  }

  override fun pickDate(date: String) {
    calls += "date:$date"
  }

  override fun cancelDialog() {
    calls += "cancel"
  }

  override fun setGrid(grid: Boolean) {
    calls += "grid:$grid"
  }

  override fun pickAction(action: GalleryAction) {
    calls += "action:$action"
  }

  override fun pickDownloadLabel(row: Int, remember: Boolean) {
    calls += "download-label:$row:$remember"
  }

  override fun pickFavoriteSlot(row: Int, note: String) {
    calls += "favorite-slot:$row:$note"
  }

  override fun confirmRemove(files: Boolean) {
    calls += "remove:$files"
  }

  override fun pickMoveLabel(row: Int) {
    calls += "move:$row"
  }

  override fun dismissSheet() {
    calls += "dismiss-sheet"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }
}

/**
 * Thumbnails without Rust: each is a gradient of its gallery's number, [failing] keys fail and
 * [gate] holds every load until it completes. A thumbnail key or a preview address in [sizes] gets
 * a picture of that width and height.
 */
class FakeImages : ImageSource {
  val loads = mutableListOf<String>()
  val previewLoads = mutableListOf<String>()
  val previewPrefetches = mutableListOf<List<PreviewKey>>()
  val prefetches = mutableListOf<List<ThumbnailKey>>()
  val trims = mutableListOf<Int>()
  var failing: Set<String> = emptySet()
  var sizes: Map<String, Pair<Int, Int>> = emptyMap()
  var gate: CompletableDeferred<Unit>? = null
  override var memoryBudget: Long = 64L * 1024 * 1024

  override suspend fun load(key: ThumbnailKey): DecodedImage {
    loads += key.key
    gate?.await()
    if (key.key in failing) throw ImageLoadException("offline")
    return sized(key.gid.toInt(), key.key)
  }

  val pictures = mutableListOf<String>()

  override suspend fun loadPicture(address: String): DecodedImage {
    pictures += address
    if (address in failing) throw ImageLoadException("offline")
    return gradient(address.length)
  }

  override suspend fun loadPreview(key: PreviewKey): DecodedImage {
    previewLoads += key.url
    gate?.await()
    if (key.url in failing) throw ImageLoadException("offline")
    return sized(key.url.length, key.url)
  }

  private fun sized(seed: Int, name: String): DecodedImage {
    val (width, height) = sizes[name] ?: return gradient(seed)
    return gradient(seed, width, height)
  }

  override fun prefetch(keys: List<ThumbnailKey>) {
    prefetches += keys
  }

  override fun prefetchPreviews(keys: List<PreviewKey>) {
    previewPrefetches += keys
  }

  override fun trimMemory(level: Int) {
    trims += level
  }

  companion object {
    /** An opaque picture, 40 by 60 unless told: the hue follows [seed], the lightness the row. */
    fun gradient(seed: Int, width: Int = 40, height: Int = 60): DecodedImage {
      val bytes = ByteArray(width * height * 4)
      for (y in 0 until height) {
        for (x in 0 until width) {
          val at = (y * width + x) * 4
          bytes[at] = ((seed * 53 + x * 3) % 256).toByte()
          bytes[at + 1] = ((seed * 97 + y * 3) % 256).toByte()
          bytes[at + 2] = ((seed * 29 + 128) % 256).toByte()
          bytes[at + 3] = 0xFF.toByte()
        }
      }
      return DecodedImage(width.toUInt(), height.toUInt(), bytes)
    }
  }
}
