package moe.tarsin.ehviewer.rust.ui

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
