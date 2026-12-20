package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.runtime.snapshots.Snapshot
import kotlin.test.assertEquals
import kotlin.test.assertNull
import org.junit.Test
import uniffi.ehviewer.PageState
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderPage

/** The reader's snapshot as the screen composes it: the screen, and a state for each page. */
class ReaderViewTest {
  private val pages = List(3) { ReaderPage(it.toUInt(), PageState.Wait, null) }

  private fun ReaderView.reading() = (screen?.body as ReaderBody.Reading).reading

  @Test
  fun theScreenLeavesThePagesOfAnOpenReaderToTheirStates() {
    val view = ReaderView(readerSnapshot(reading(pages, slider = 2)))
    assertEquals(emptyList(), view.reading().pages)
    assertEquals(2u, view.reading().slider)
    assertEquals(3, view.pages.size)
    assertEquals(pages, List(3) { view.pages[it] })
  }

  @Test
  fun aPageThatChangesIsTheOnlyStateThatChanges() {
    val view = ReaderView(readerSnapshot(reading(pages)))
    Snapshot.sendApplyNotifications()
    val changed = mutableSetOf<Any>()
    val observer = Snapshot.registerApplyObserver { states, _ -> changed.addAll(states) }
    val loading = pages[1].copy(state = PageState.Loading(0.5f))
    view.show(readerSnapshot(reading(listOf(pages[0], loading, pages[2]))))
    Snapshot.sendApplyNotifications()
    observer.dispose()
    assertEquals(1, changed.size)
    assertEquals(loading, view.pages[1])
    assertEquals(pages[0], view.pages[0])
  }

  @Test
  fun anotherNumberOfPagesReplacesThePages() {
    val view = ReaderView(readerSnapshot(reading(pages)))
    val ready = ReaderPage(0u, PageState.Ready(7u, listOf(0u), 1u), null)
    view.show(readerSnapshot(reading(listOf(ready))))
    assertEquals(1, view.pages.size)
    assertEquals(ready, view.pages[0])
  }

  @Test
  fun aScreenWithoutAnOpenReaderIsShownAsItIs() {
    val view = ReaderView(null)
    assertNull(view.screen)
    assertEquals(0, view.pages.size)
    val failed = readerSnapshot(ReaderBody.Failed("/a/b.cbz (No such file)"))
    view.show(failed)
    assertEquals(failed, view.screen)
    view.show(null)
    assertNull(view.screen)
  }
}
