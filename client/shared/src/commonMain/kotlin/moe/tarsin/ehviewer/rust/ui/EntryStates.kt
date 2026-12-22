package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import uniffi.ehviewer.StackEntry

/** The key the saved state of [entry]'s screen is kept under; a restored entry keeps its id. */
internal fun entryStateKey(entry: StackEntry): String = entry.id.toString()

/**
 * What the screens of [stack] saved, such as their scroll positions: an entry that another one
 * covers keeps it, and one that left the stack loses it.
 */
@Composable
internal fun rememberEntryStates(stack: List<StackEntry>): SaveableStateHolder {
  val states = rememberSaveableStateHolder()
  // The keys of the last stack, saved along with the states they name.
  val kept = rememberSaveable { ArrayList<String>() }
  val keys = stack.map(::entryStateKey)
  // A removed key is not saved again, whether its screen is already disposed or still composed.
  SideEffect {
    // The stack is empty only until the services run; the restored states wait for it.
    if (keys.isEmpty()) return@SideEffect
    for (key in kept) if (key !in keys) states.removeState(key)
    kept.clear()
    kept.addAll(keys)
  }
  return states
}
