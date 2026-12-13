package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.screen.ListLoad
import com.hippo.ehviewer.bridge.screen.ListPagingWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** [moveForLoad] against Rust's recorded answers: what each load does to the query. */
class ListPagingTest {
  private val steps = mutableListOf<String>()

  private val recorder =
    object : ListPageSteps {
      override fun goToPage(page: Int) {
        steps += "page $page"
      }

      override fun indexBefore(key: String) {
        steps += "before $key"
      }

      override fun indexAfter(key: String) {
        steps += "after $key"
      }
    }

  private fun move(load: ListLoad, key: String?, numbered: Boolean) =
    moveForLoad(load, key, numbered, recorder, ListPagingWire::nativeCall)

  @Test
  fun aToplistLoadGoesToThePageItsKeyNumbers() {
    assertEquals(PageLinks.NUMBERED, move(ListLoad.APPEND, "8", numbered = true))
    assertEquals(PageLinks.NUMBERED, move(ListLoad.PREPEND, "6", numbered = true))
    assertEquals(PageLinks.NUMBERED, move(ListLoad.REFRESH, "7", numbered = true))
    assertEquals(listOf("page 8", "page 6", "page 7"), steps)
  }

  @Test
  fun aToplistsFirstLoadStaysOnTheQuerysPage() {
    assertEquals(PageLinks.NUMBERED, move(ListLoad.REFRESH, null, numbered = true))
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aLinkedListMovesBeforeOrAfterTheKey() {
    assertEquals(PageLinks.LINKED, move(ListLoad.APPEND, "3000004", numbered = false))
    assertEquals(PageLinks.LINKED, move(ListLoad.PREPEND, "3001001", numbered = false))
    assertEquals(PageLinks.LINKED, move(ListLoad.REFRESH, "1", numbered = false))
    assertEquals(listOf("after 3000004", "before 3001001", "before 1"), steps)
  }

  @Test
  fun aLinkedListsFirstLoadLoadsTheQueryAsItIs() {
    assertEquals(PageLinks.LINKED, move(ListLoad.REFRESH, null, numbered = false))
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aLoadBeforeOrAfterAPageWithoutAKeyIsRefused() {
    assertFailsWith<RustFailureException> { move(ListLoad.PREPEND, null, numbered = false) }
    assertFailsWith<RustFailureException> { move(ListLoad.APPEND, null, numbered = true) }
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aToplistKeyThatIsNotANumberFails() {
    assertFailsWith<NumberFormatException> { move(ListLoad.APPEND, "next", numbered = true) }
  }
}
