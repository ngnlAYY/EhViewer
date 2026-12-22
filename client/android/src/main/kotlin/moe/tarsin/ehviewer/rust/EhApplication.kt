package moe.tarsin.ehviewer.rust

import android.app.Application
import uniffi.ehviewer.recordCrash

/**
 * The application of every process: it hands the exceptions no code caught to Rust, which writes the
 * crash report.
 */
class EhApplication : Application() {
  override fun onCreate() {
    super.onCreate()
    recordUncaughtExceptions(::recordCrash)
  }

  companion object {
    /**
     * Passes each uncaught exception to [record], with the name of its thread and its stack trace,
     * and then to the handler installed before. A failure of [record] is ignored.
     */
    fun recordUncaughtExceptions(record: (thread: String, stackTrace: String) -> Unit) {
      val previous = Thread.getDefaultUncaughtExceptionHandler()
      Thread.setDefaultUncaughtExceptionHandler { thread, failure ->
        runCatching { record(thread.name, failure.stackTraceToString()) }
        previous?.uncaughtException(thread, failure)
      }
    }
  }
}
