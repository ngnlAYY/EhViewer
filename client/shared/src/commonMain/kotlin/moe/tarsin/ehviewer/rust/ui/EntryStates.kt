package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import uniffi.ehviewer.StackEntry

/**
 * The key the saved state of [entry]'s screen is kept under. A new process numbers its entries
 * anew, so the key names the session too: an entry never gets the state another one saved.
 */
internal fun entryStateKey(session: ShellSession, entry: StackEntry): String =
  "${session.instance}/${entry.id}"

/**
 * What the screens of [stack] saved, such as their scroll positions: an entry that another one
 * covers keeps it, and one that left the stack loses it.
 */
@Composable
internal fun rememberEntryStates(
  stack: List<StackEntry>,
  session: ShellSession,
): SaveableStateHolder {
  val states = rememberSaveableStateHolder()
  // The keys of the last stack, saved along with the states they name.
  val kept = rememberSaveable { ArrayList<String>() }
  val keys = stack.map { entryStateKey(session, it) }
  // A removed key is not saved again, whether its screen is already disposed or still composed.
  SideEffect {
    for (key in kept) if (key !in keys) states.removeState(key)
    kept.clear()
    kept.addAll(keys)
  }
  return states
}
