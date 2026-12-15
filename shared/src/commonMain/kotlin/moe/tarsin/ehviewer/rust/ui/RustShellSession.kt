package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.ehviewer.Appearance
import uniffi.ehviewer.AppearanceListener
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.PlatformFacts
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.Shell
import uniffi.ehviewer.ShellIntent
import uniffi.ehviewer.ShellListener
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.ThemeSnapshot

/**
 * The session over the Rust shell: it starts the services and the navigator, mirrors the snapshot
 * and the theme's settings on each change notice and passes the inputs on. [entryChanges] carries
 * the id of an entry whose view data changed, for the screens that follow a handle of their entry.
 */
class RustShellSession(locales: List<String>, facts: PlatformFacts, restored: SavedStack?) :
  ShellSession {
  private val lock = Any()
  private val entries = MutableSharedFlow<ULong>(extraBufferCapacity = 64)
  private val shell: Shell
  private val state: MutableStateFlow<ShellSnapshot>
  private val appearance: Appearance
  private val themeState: MutableStateFlow<ThemeSnapshot>

  init {
    val themeListener =
      object : AppearanceListener {
        override fun changed() {
          synchronized(lock) { themeState.value = appearance.snapshot() }
        }
      }
    val listener =
      object : ShellListener {
        override fun changed() {
          // The first notice may come while the constructor still holds the lock.
          synchronized(lock) { state.value = shell.snapshot() }
        }

        override fun entryChanged(entry: ULong) {
          entries.tryEmit(entry)
        }
      }
    synchronized(lock) {
      appearance = Appearance.open(themeListener)
      themeState = MutableStateFlow(appearance.snapshot())
      shell = Shell.start(locales, facts, restored, listener)
      state = MutableStateFlow(shell.snapshot())
    }
  }

  override val snapshot: StateFlow<ShellSnapshot>
    get() = state.asStateFlow()

  /** The ids of the entries whose view data changed. */
  val entryChanges: SharedFlow<ULong>
    get() = entries.asSharedFlow()

  override fun select(destination: DrawerDestination) = shell.select(destination)

  override fun drawerSettled(open: Boolean) = shell.drawerSettled(open)

  override fun back(): Boolean = shell.back()

  override fun confirmUrlText(text: String) = shell.confirmUrlText(text)

  override fun dismissDialog() = shell.dismissDialog()

  override fun saveStack(): SavedStack? = shell.saveStack()

  override val theme: StateFlow<ThemeSnapshot>
    get() = themeState.asStateFlow()

  override fun reloadTheme() = appearance.reload()

  /** Replaces the device's language tags, most preferred first. */
  fun setLocales(locales: List<String>) = shell.setLocales(locales)

  /** Takes the intents the activities delivered to the platform's queue. */
  fun receiveIntents() = shell.receiveIntents()

  /** An intent the activity received. */
  fun openIntent(intent: ShellIntent) = shell.openIntent(intent)

  /** Asks for the permission to post notifications where the platform asks for it. */
  fun askNotifications() = shell.askNotifications()
}
