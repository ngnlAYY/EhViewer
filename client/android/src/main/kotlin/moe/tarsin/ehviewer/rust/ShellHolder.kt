package moe.tarsin.ehviewer.rust

import moe.tarsin.ehviewer.rust.ui.RustShellSession
import uniffi.ehviewer.PlatformFacts
import uniffi.ehviewer.SavedStack

/**
 * The one session of the process: the navigator exists once per process, so an activity that is
 * created again (a changed language, say) finds the session its predecessor started.
 */
object ShellHolder {
  @Volatile private var session: RustShellSession? = null

  /** The first caller starts the session; a later one only sets its locales. */
  @Synchronized
  fun obtain(
    locales: List<String>,
    facts: PlatformFacts,
    restored: SavedStack?,
  ): RustShellSession =
    session?.also { it.setLocales(locales) }
      ?: RustShellSession(locales, facts, restored).also { session = it }

  /**
   * A new activity attached: the running session sets the window's state on it, ends an open URL
   * prompt and restarts intent handling that stopped. The call returns before the activity's first
   * frame, whose window changes Rust queued on the main thread.
   */
  fun attached() {
    session?.attached()
  }

  fun receiveIntents() {
    session?.receiveIntents()
  }

  fun trimMemory(level: Int) {
    session?.trimMemory(level)
  }
}
