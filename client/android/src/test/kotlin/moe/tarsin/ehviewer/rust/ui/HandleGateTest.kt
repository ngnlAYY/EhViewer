package moe.tarsin.ehviewer.rust.ui

import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Test

/** The gate of a handle: which calls run and when the handle is released. */
class HandleGateTest {
  private var released = 0
  private val gate = HandleGate { released++ }

  @Test
  fun aCallRunsWhileTheHandleIsOpenAndClosingReleasesTheHandleOnce() {
    assertEquals("answer", gate.call("gone") { "answer" })
    assertEquals(0, released)
    gate.close()
    gate.close()
    assertEquals(1, released)
  }

  @Test
  fun aCallThatStartsOnceTheHandleClosedGivesItsFallbackAndDoesNotRun() {
    gate.close()
    var ran = false
    assertEquals(
      "gone",
      gate.call("gone") {
        ran = true
        "answer"
      },
    )
    assertFalse(ran)
    assertEquals(1, released)
  }

  @Test
  fun aHandleThatClosesWhileCallsRunIsReleasedAfterTheLastOfThem() {
    val answer =
      gate.call("gone") {
        gate.call("gone") {
          gate.close()
          assertEquals(0, released)
          assertEquals("gone", gate.call("gone") { "late" })
        }
        assertEquals(0, released)
        "answer"
      }
    assertEquals("answer", answer)
    assertEquals(1, released)
  }

  @Test
  fun aCallThatFailsStillLetsTheHandleBeReleased() {
    assertFailsWith<IllegalArgumentException> {
      gate.call(Unit) {
        gate.close()
        throw IllegalArgumentException("failed")
      }
    }
    assertEquals(1, released)
  }

  @Test
  fun callsFromOtherThreadsNeverRunOnAReleasedHandle() {
    repeat(200) {
      val gone = AtomicBoolean(false)
      val ranOnReleased = AtomicBoolean(false)
      val shared = HandleGate { gone.set(true) }
      val start = CountDownLatch(1)
      val callers =
        List(4) {
          thread {
            start.await()
            repeat(1000) { shared.call(Unit) { if (gone.get()) ranOnReleased.set(true) } }
          }
        }
      start.countDown()
      shared.close()
      callers.forEach { it.join() }
      assertTrue(gone.get())
      assertFalse(ranOnReleased.get())
    }
  }
}
