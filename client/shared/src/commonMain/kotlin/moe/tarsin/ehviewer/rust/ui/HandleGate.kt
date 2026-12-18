package moe.tarsin.ehviewer.rust.ui

import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized

/**
 * Lets the calls that other threads make into a handle run only while the handle is open. A call
 * that starts once [close] was called gives its fallback instead, and [release], which closes the
 * handle, runs once: when [close] is called, or after the calls that run then.
 */
class HandleGate(private val release: () -> Unit) {
  private val lock = SynchronizedObject()
  private var running = 0
  private var closed = false

  /** The answer of [call], or [gone] once [close] was called. */
  fun <R> call(gone: R, call: () -> R): R {
    val open =
      synchronized(lock) {
        if (!closed) running++
        !closed
      }
    if (!open) return gone
    try {
      return call()
    } finally {
      if (synchronized(lock) { --running == 0 && closed }) release()
    }
  }

  /** Closes the handle once no call runs; a call that starts from now on gives its fallback. */
  fun close() {
    val idle =
      synchronized(lock) {
        val first = !closed
        closed = true
        first && running == 0
      }
    if (idle) release()
  }
}
