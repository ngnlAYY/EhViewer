package moe.tarsin.ehviewer.rust.ui

import kotlin.test.assertEquals
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Test
import uniffi.ehviewer.RowPatch

class RowStoreTest {
  private data class Row(val id: Int, val title: String)

  private fun rows(vararg titles: String) = titles.mapIndexed(::Row)

  private fun patch(revision: Int, total: Int, at: List<Int>? = null) =
    RowPatch(revision.toULong(), total.toUInt(), at?.map(Int::toUInt))

  @Test
  fun aWholeListIsHeldWithItsRevision() {
    val store = RowStore<Row>()
    assertEquals(0uL, store.revision)
    val held = store.merge(patch(3, 2), rows("a", "b"))
    assertEquals(rows("a", "b"), held)
    assertEquals(3uL, store.revision)
  }

  @Test
  fun anEmptyPatchKeepsTheSameList() {
    val store = RowStore<Row>()
    val held = store.merge(patch(1, 2), rows("a", "b"))
    assertSame(held, store.merge(patch(2, 2, emptyList()), emptyList()))
    assertEquals(2uL, store.revision)
  }

  @Test
  fun aPatchReplacesAndAppendsRowsAndKeepsTheOthers() {
    val store = RowStore<Row>()
    val first = store.merge(patch(1, 2), rows("a", "b"))
    val next = store.merge(patch(2, 3, listOf(1, 2)), listOf(Row(1, "B"), Row(2, "c")))
    assertEquals(rows("a", "B", "c"), next)
    assertNotSame(first, next)
    assertSame(first[0], next[0])
  }

  @Test
  fun aReadWithRowsAsksWithTheHeldRevisionAndMerges() {
    val asked = mutableListOf<ULong>()
    var sent: Pair<RowPatch, List<Row>>? = patch(1, 2) to rows("a", "b")
    val read =
      rowReads({ held -> sent.also { asked += held } }) { came, store: RowStore<Row> ->
        came.first to store.merge(came.first, came.second)
      }
    assertEquals(rows("a", "b"), read()?.second)
    sent = patch(2, 2, listOf(1)) to listOf(Row(1, "B"))
    assertEquals(rows("a", "B"), read()?.second)
    sent = null
    assertNull(read())
    assertEquals(listOf<ULong>(0uL, 1uL, 2uL), asked)
  }

  @Test
  fun aViewIsKeptWhileItsEntryStays() {
    val kept = KeptViews()
    val state = MutableStateFlow<Int?>(null)
    val first = kept.of(1uL) { viewOf(Unit, state) }
    kept.retain(setOf(1uL))
    assertSame(first, kept.of(1uL) { viewOf(Unit, state) })
    kept.retain(emptySet())
    assertNotSame(first, kept.of(1uL) { viewOf(Unit, state) })
  }

  @Test
  fun aWholeListKeepsTheInstancesOfUnchangedRows() {
    val store = RowStore<Row>()
    val first = store.merge(patch(1, 2), rows("a", "b"))
    assertSame(first, store.merge(patch(2, 2), rows("a", "b")))
    val shorter = store.merge(patch(3, 1), rows("a"))
    assertEquals(rows("a"), shorter)
    assertSame(first[0], shorter[0])
  }
}
