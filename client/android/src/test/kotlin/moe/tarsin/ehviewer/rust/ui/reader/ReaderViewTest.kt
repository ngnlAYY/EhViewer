package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.snapshots.Snapshot
import kotlin.test.assertEquals
import kotlin.test.assertSame
import org.junit.Test
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.RowPatch

/** The reader's snapshot as the screen composes it: the screen, and a state for each page. */
class ReaderViewTest {
  private val pages = List(3) { ReaderPage(it.toUInt(), PageState.Wait, null) }

  private fun ReaderView.reading() = (screen.body as ReaderBody.Reading).reading

  private fun patched(revision: ULong, total: Int, at: List<UInt>?, sent: List<ReaderPage>) =
    readerSnapshot(reading(sent).copy(patch = RowPatch(revision, total.toUInt(), at)))

  private fun ReaderPages.all() = List(size) { this[it] }

  @Test
  fun theScreenLeavesThePagesOfAnOpenReaderToTheirStates() {
    val held = ReaderPages()
    val view = held.show(readerSnapshot(reading(pages, slider = 2)))
    assertSame(held, view.pages)
    assertEquals(emptyList(), view.reading().pages)
    assertEquals(2u, view.reading().slider)
    assertEquals(pages, held.all())
    assertEquals(1uL, held.revision)
  }

  @Test
  fun aPatchWritesTheStatesOfThePagesItSendsAndNoOther() {
    val held = ReaderPages()
    val first = held.show(patched(1uL, 3, null, pages))
    Snapshot.sendApplyNotifications()
    val changed = mutableSetOf<Any>()
    val observer = Snapshot.registerApplyObserver { states, _ -> changed.addAll(states) }
    val loading = pages[1].copy(state = PageState.Loading(0.5f))
    val second = held.show(patched(2uL, 3, listOf(1u), listOf(loading)))
    Snapshot.sendApplyNotifications()
    observer.dispose()
    assertEquals(1, changed.size)
    assertEquals(listOf(pages[0], loading, pages[2]), held.all())
    assertEquals(2uL, held.revision)
    assertEquals(first, second)
  }

  @Test
  fun aPatchOfAListThatGrewAppendsItsNewPages() {
    val held = ReaderPages()
    held.show(patched(1uL, 1, null, pages.take(1)))
    held.show(patched(2uL, 3, listOf(1u, 2u), pages.drop(1)))
    assertEquals(pages, held.all())
  }

  @Test
  fun aWholeListOfAnotherLengthReplacesThePages() {
    val held = ReaderPages()
    held.show(patched(1uL, 3, null, pages))
    val ready = ReaderPage(0u, PageState.Ready(7u, listOf(0u), 1u), null)
    held.show(patched(2uL, 1, null, listOf(ready)))
    assertEquals(listOf(ready), held.all())
  }

  @Test
  fun aScreenWithoutAnOpenReaderIsShownAsItIs() {
    val held = ReaderPages()
    val failed = readerSnapshot(ReaderBody.Failed("/a/b.cbz (No such file)"))
    assertEquals(failed, held.show(failed).screen)
    assertEquals(0, held.size)
    assertEquals(0uL, held.revision)
  }
}
