package com.hippo.ehviewer.ui.main

import com.hippo.ehviewer.bridge.screen.ListPullWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

/** [pullList] and [planPullOffered] against Rust's recorded answers. */
class ListPullTest {
  private val call = ListPullWire::nativeCall

  private val steps = mutableListOf<String>()

  /** Completes when the list's loads settle. */
  private val loads = CompletableDeferred<Unit>()

  private val recorder =
    object : PullSteps {
      override fun showRefreshing() {
        steps += "show"
      }

      override fun reload() {
        steps += "reload"
      }

      override fun retryFailed() {
        steps += "retry"
      }

      override suspend fun awaitLoads() {
        steps += "await"
        loads.await()
      }

      override fun hideRefreshing() {
        steps += "hide"
      }
    }

  @Test
  fun aPullIsOfferedOnlyOnceTheReloadSettles() {
    assertTrue(planPullOffered(settled = true, call))
    assertFalse(planPullOffered(settled = false, call))
  }

  @Test
  fun aPullAtTheStartReloadsAndShowsTheIndicatorUntilTheLoadsSettle() =
    runBlocking(Dispatchers.Unconfined) {
      val pull = pullList(this, atStart = true, recorder, call)
      assertEquals(listOf("show", "reload", "await"), steps)
      loads.complete(Unit)
      pull.join()
      assertEquals(listOf("show", "reload", "await", "hide"), steps)
    }

  @Test
  fun aPullElsewhereLoadsAgainWhatFailed() =
    runBlocking(Dispatchers.Unconfined) {
      val pull = pullList(this, atStart = false, recorder, call)
      loads.complete(Unit)
      pull.join()
      assertEquals(listOf("show", "retry", "await", "hide"), steps)
    }
}
