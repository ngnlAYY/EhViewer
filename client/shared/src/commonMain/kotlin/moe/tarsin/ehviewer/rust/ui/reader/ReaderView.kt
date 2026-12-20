package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSnapshot

/** The pages of the reader, each a state of its own: reading a page follows that page only. */
@Stable
class ReaderPages {
  private var states by mutableStateOf(emptyList<MutableState<ReaderPage>>())

  /** The number of pages. */
  val size: Int
    get() = states.size

  /** Page [index]. */
  operator fun get(index: Int): ReaderPage = states[index].value

  /** Takes [pages] as the pages now; a page that is as it was changes nothing. */
  fun show(pages: List<ReaderPage>) {
    val current = states
    if (current.size == pages.size) {
      for (index in pages.indices) current[index].value = pages[index]
    } else {
      states = pages.map { mutableStateOf(it) }
    }
  }
}

/**
 * The reader's snapshot as the screen composes it. [screen] is the snapshot without the pages of an
 * open reader, which [pages] holds: a page that loads composes its own item and leaves the rest of
 * the screen as it is.
 */
@Stable
class ReaderView(initial: ReaderSnapshot?) {
  /** The pages of the open reader. */
  val pages = ReaderPages()

  /** The screen; the list of pages of its open reader is empty, [pages] has them. */
  var screen: ReaderSnapshot? by mutableStateOf(null)
    private set

  init {
    show(initial)
  }

  /** Takes [snapshot] as the screen now. */
  fun show(snapshot: ReaderSnapshot?) {
    val body = snapshot?.body
    screen =
      if (body is ReaderBody.Reading) {
        pages.show(body.reading.pages)
        snapshot.copy(body = ReaderBody.Reading(body.reading.copy(pages = emptyList())))
      } else {
        snapshot
      }
  }
}
