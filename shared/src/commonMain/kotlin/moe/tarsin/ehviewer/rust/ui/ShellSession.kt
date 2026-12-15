package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.StateFlow
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.ShellSnapshot

/**
 * What the UI reads of the application root and the inputs it sends. The snapshot is Rust's; every
 * input is a call into the navigator.
 */
interface ShellSession {
  /** The shell as Rust shows it now; it moves when the listener of the Rust side is told. */
  val snapshot: StateFlow<ShellSnapshot>

  /** Opens a drawer entry and closes the drawer. */
  fun select(destination: DrawerDestination)

  /** The drawer settled open or closed after the user's gesture or the program's animation. */
  fun drawerSettled(open: Boolean)

  /** Back was pressed or swiped; false when nothing in the application took it. */
  fun back(): Boolean

  /** The URL prompt was confirmed with the edited text. */
  fun confirmUrlText(text: String)

  /** The URL prompt was dismissed. */
  fun dismissDialog()

  /** The back stack for the platform's saved state; null until the services run. */
  fun saveStack(): SavedStack?
}
