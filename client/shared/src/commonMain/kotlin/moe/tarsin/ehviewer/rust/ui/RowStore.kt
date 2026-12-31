package moe.tarsin.ehviewer.rust.ui

import kotlinx.atomicfu.locks.reentrantLock
import kotlinx.atomicfu.locks.withLock
import uniffi.ehviewer.RowPatch

/**
 * The rows of one list as its screen holds them, brought up to date by the patch of each snapshot.
 * A snapshot is read with [revision], so Rust sends only the rows that changed since. One reader
 * uses a store at a time.
 */
class RowStore<T> {
  /** The revision of the held rows; 0 while none are held. */
  var revision: ULong = 0uL
    private set

  private var rows: List<T> = emptyList()

  /**
   * The list after `patch` placed the rows of `sent`. It is the list held before when no row
   * changed, and a row equal to the one at its place keeps that instance.
   */
  fun merge(patch: RowPatch, sent: List<T>): List<T> {
    val at = patch.at
    val total = if (at == null) sent.size else patch.total.toInt()
    var changed = total != rows.size
    if (at == null || at.isNotEmpty() || changed) {
      var next = 0
      val merged =
        List(total) { index ->
          val held = rows.getOrNull(index)
          val row =
            when {
              at == null -> sent[index]
              next < at.size && at[next].toInt() == index -> sent[next++]
              else -> rows[index]
            }
          if (held != null && held == row) {
            held
          } else {
            changed = true
            row
          }
        }
      if (changed) rows = merged
    }
    revision = patch.revision
    return rows
  }
}

/**
 * The read of a screen with rows: [read] asks with the revision of the held rows and [merged]
 * places the rows that came. The calls wait for each other: a read whose screen left still runs on
 * its worker when the screen enters again.
 */
fun <T, S : Any> rowReads(read: (held: ULong) -> S?, merged: (S, RowStore<T>) -> S): () -> S? {
  val lock = reentrantLock()
  val rows = RowStore<T>()
  return { lock.withLock { read(rows.revision)?.let { merged(it, rows) } } }
}

/**
 * The views of the entries with rows, each kept while its entry stays in the stack, so that a
 * screen that enters again reads only what changed.
 */
class KeptViews {
  private val lock = reentrantLock()
  private val views = HashMap<ULong, EntryView<*, *>>()

  /** The view of [entry], made by [open] when none is kept. */
  fun <V : EntryView<*, *>> of(entry: ULong, open: () -> V): V {
    // The destination of an entry never changes, so neither does the kind of its view.
    @Suppress("UNCHECKED_CAST") val kept = lock.withLock { views[entry] } as V?
    // Opening reaches Rust, whose change notices take locks, so none is held meanwhile.
    return kept ?: open().also { lock.withLock { views[entry] = it } }
  }

  fun retain(entries: Set<ULong>) {
    lock.withLock { views.keys.retainAll(entries) }
  }
}
