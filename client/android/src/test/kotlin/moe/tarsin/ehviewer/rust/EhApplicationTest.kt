package moe.tarsin.ehviewer.rust

import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.After
import org.junit.Before
import org.junit.Test

/** Uncaught exceptions are recorded and then reach the handler installed before. */
class EhApplicationTest {
  private var original: Thread.UncaughtExceptionHandler? = null
  private val calls = mutableListOf<String>()

  @Before
  fun install() {
    original = Thread.getDefaultUncaughtExceptionHandler()
    Thread.setDefaultUncaughtExceptionHandler { thread, failure ->
      calls += "previous ${thread.name} ${failure.message}"
    }
  }

  @After
  fun restore() {
    Thread.setDefaultUncaughtExceptionHandler(original)
  }

  private fun crash() {
    val failure = IllegalStateException("outer", IllegalArgumentException("root"))
    Thread.getDefaultUncaughtExceptionHandler()!!.uncaughtException(Thread("worker"), failure)
  }

  @Test
  fun theStackTraceWithItsCausesIsRecordedBeforeThePreviousHandlerRuns() {
    EhApplication.recordUncaughtExceptions { thread, stackTrace ->
      assertTrue("java.lang.IllegalStateException: outer" in stackTrace)
      assertTrue("Caused by: java.lang.IllegalArgumentException: root" in stackTrace)
      calls += "record $thread"
    }
    crash()
    assertEquals(listOf("record worker", "previous worker outer"), calls)
  }

  @Test
  fun aRecordThatFailsStillReachesThePreviousHandler() {
    EhApplication.recordUncaughtExceptions { _, _ -> throw UnsatisfiedLinkError() }
    crash()
    assertEquals(listOf("previous worker outer"), calls)
  }
}
