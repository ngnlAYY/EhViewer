package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.flow.Flow
import moe.tarsin.ehviewer.rust.ui.EntryView
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSnapshot
import uniffi.ehviewer.RowPatch

/**
 * The pages of the reader, each a state of its own: reading a page follows that page only. The
 * patch of each snapshot brings them up to date, and [kept] gives the page of an image whose pixels
 * the platform keeps. One reader of snapshots uses them at a time.
 */
@Stable
class ReaderPages(private val kept: (ULong) -> PageBitmap? = { null }) {
  private var states by mutableStateOf(emptyList<MutableState<ReaderPage>>())

  /** The revision of the held pages, which a snapshot is read with; 0 while none are held. */
  var revision: ULong = 0uL
    private set

  /** The number of pages. */
  val size: Int
    get() = states.size

  /** Page [index]. */
  operator fun get(index: Int): ReaderPage = states[index].value

  /** The page of image [image] when the platform keeps its pixels, or null. */
  fun uploadedPage(image: ULong): PageBitmap? = kept(image)

  /**
   * Writes the pages [sent] to the places [patch] names; no other page is touched, and a page that
   * is as it was changes nothing.
   */
  fun merge(patch: RowPatch, sent: List<ReaderPage>) {
    Snapshot.withMutableSnapshot {
      val at = patch.at
      if (at == null) {
        val held = states
        if (held.size == sent.size) {
          for (index in sent.indices) held[index].value = sent[index]
        } else {
          states = sent.map { mutableStateOf(it) }
        }
      } else {
        val total = patch.total.toInt()
        if (total != states.size) {
          // The places past the held pages are among the patched ones, which ascend.
          val resized = ArrayList(states.subList(0, minOf(total, states.size)))
          for (i in at.indices) {
            if (at[i].toInt() >= resized.size) resized.add(mutableStateOf(sent[i]))
          }
          states = resized
        }
        val held = states
        for (i in at.indices) held[at[i].toInt()].value = sent[i]
      }
    }
    revision = patch.revision
  }

  /** Takes the pages of [snapshot] and gives the screen it shows. */
  fun show(snapshot: ReaderSnapshot): ReaderView {
    val body = snapshot.body
    if (body !is ReaderBody.Reading) return ReaderView(snapshot, this)
    val reading = body.reading
    merge(reading.patch, reading.pages)
    val screen = reading.copy(pages = emptyList(), patch = MERGED)
    return ReaderView(snapshot.copy(body = ReaderBody.Reading(screen)), this)
  }
}

/** The patch of a screen whose pages are merged, so that screens differ only in what they show. */
private val MERGED = RowPatch(0uL, 0u, null)

/**
 * The reader's screen as one snapshot shows it: [screen] without the pages of an open reader, which
 * [pages] holds. A page that loads composes its own item and leaves the rest of the screen as it
 * is.
 */
data class ReaderView(val screen: ReaderSnapshot, val pages: ReaderPages)

/**
 * The reader behind [reader], read again on [worker] after each notice of [changes]; [kept] gives
 * the pages whose pixels the platform keeps.
 */
fun readerView(
  reader: ReaderInterface,
  changes: Flow<*>,
  kept: (ULong) -> PageBitmap?,
  worker: CoroutineContext,
): EntryView<ReaderInterface, ReaderView> {
  val pages = ReaderPages(kept)
  val read = { reader.snapshot(pages.revision)?.let(pages::show) }
  return EntryView(reader, read, changes, read, worker)
}
