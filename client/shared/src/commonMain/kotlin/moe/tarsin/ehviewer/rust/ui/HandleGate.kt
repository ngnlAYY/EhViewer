package moe.tarsin.ehviewer.rust.ui

import kotlin.coroutines.CoroutineContext
import kotlinx.atomicfu.locks.SynchronizedObject
import kotlinx.atomicfu.locks.synchronized
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.withContext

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

  /**
   * What [read] gives now and after each change of [notices] while the handle is open. The first
   * value is read where the flow is collected, so its collector has it at once; each later one is
   * read on [worker]. The notices that come while a value is read or shown end in one read, and a
   * value during whose read a notice came is left out for the one read after that notice: the
   * collector never gets a value older than a notice its own thread has seen.
   */
  fun <T> follow(notices: StateFlow<*>, worker: CoroutineContext, read: () -> T): Flow<T> = flow {
    var first = true
    notices.collect { notice ->
      val answer = if (first) answer(read) else withContext(worker) { answer(read) }
      first = false
      if (answer != null && notices.value == notice) emit(answer.value)
    }
  }

  private class Answer<T>(val value: T)

  private fun <T> answer(read: () -> T): Answer<T>? = call(null) { Answer(read()) }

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
