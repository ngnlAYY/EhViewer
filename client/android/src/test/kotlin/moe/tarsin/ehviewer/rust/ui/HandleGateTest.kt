package moe.tarsin.ehviewer.rust.ui

import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotSame
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.yield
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

  @Test
  fun theFirstValueIsReadWhereTheFlowIsCollectedAndTheLaterOnesOnTheWorker() {
    Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { worker ->
      val readers = Collections.synchronizedList(mutableListOf<Thread>())
      val notices = MutableStateFlow(0)
      val values = Channel<Int>(Channel.UNLIMITED)
      runBlocking {
        val collecting = launch {
          gate
            .follow(notices, worker) {
              readers += Thread.currentThread()
              readers.size
            }
            .collect(values::send)
        }
        assertEquals(1, values.receive())
        notices.value++
        assertEquals(2, values.receive())
        collecting.cancel()
      }
      assertSame(Thread.currentThread(), readers[0])
      assertNotSame(Thread.currentThread(), readers[1])
    }
  }

  @Test
  fun theNoticesThatComeWhileAValueIsReadEndInOneReadAndLeaveThatValueOut() {
    Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { worker ->
      val reading = CompletableDeferred<Unit>()
      val release = CountDownLatch(1)
      val notices = MutableStateFlow(0)
      val values = Channel<Int>(Channel.UNLIMITED)
      var reads = 0
      runBlocking {
        val collecting = launch {
          gate
            .follow(notices, worker) {
              if (++reads == 2) {
                reading.complete(Unit)
                release.await()
              }
              reads
            }
            .collect(values::send)
        }
        assertEquals(1, values.receive())
        notices.value++
        reading.await()
        repeat(3) { notices.value++ }
        release.countDown()
        assertEquals(3, values.receive())
        collecting.cancel()
      }
      assertEquals(3, reads)
    }
  }

  @Test
  fun aNoticeThatComesOnceTheHandleClosedIsReadNoMore() {
    Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { worker ->
      val notices = MutableStateFlow(0)
      val values = Channel<Int>(Channel.UNLIMITED)
      var reads = 0
      runBlocking {
        val collecting = launch { gate.follow(notices, worker) { ++reads }.collect(values::send) }
        assertEquals(1, values.receive())
        gate.close()
        notices.value++
        yield()
        withContext(worker) {}
        collecting.cancel()
        assertTrue(values.tryReceive().isFailure)
      }
      assertEquals(1, reads)
      assertEquals(1, released)
    }
  }
}
