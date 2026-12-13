package com.hippo.ehviewer.ui.main

import arrow.core.Either
import arrow.core.Option
import com.hippo.ehviewer.bridge.screen.ImageLimitsView
import com.hippo.ehviewer.bridge.screen.ImageLimitsWire
import com.hippo.ehviewer.bridge.screen.LimitsSummary
import com.hippo.ehviewer.client.parser.Funds
import com.hippo.ehviewer.client.parser.HomeParser
import com.hippo.ehviewer.client.parser.Limits
import java.io.IOException
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout

/**
 * The account button's steps and the shared limits without the site or the session: every Rust
 * answer comes from `image_limits_wire.tsv`, and the sources are fakes that record each step.
 */
class AvatarControllerTest {
  private val steps = mutableListOf<String>()
  private var failing: String? = null
  private val loads = ArrayDeque<CompletableDeferred<HomeParser.Result>>()

  private fun step(name: String) {
    steps += name
    if (name == failing) throw IOException(name)
  }

  private val sources =
    object : AccountSources {
      override suspend fun fetchLimits(): HomeParser.Result {
        step("fetch")
        return loads.removeFirstOrNull()?.await() ?: counted()
      }

      override suspend fun resetLimits() = step("reset")

      override suspend fun signOut() = step("signOut")
    }

  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
  private val limits = ImageLimits(ImageLimitsWire::nativeCall, sources, scope)

  private val controller =
    AvatarController(
      limits = limits,
      showLimits = { reset ->
        steps += "show"
        reset()
      },
      confirmSignIn = { steps += "confirm" },
      showFailure = { steps += "failure ${it.message}" },
    )

  @AfterTest fun stop() = scope.cancel()

  private fun counted() = HomeParser.Result(Limits(120, 5_000, 40), Funds(1_200, 30))

  private suspend fun awaitAnswer(predicate: (LimitsAnswer) -> Boolean) =
    withTimeout(TIMEOUT) { limits.answer.first(predicate) }

  private val LimitsAnswer.view: ImageLimitsView?
    get() = getOrNull()?.getOrNull()

  private suspend fun awaitView() = checkNotNull(awaitAnswer { it.view != null }.view)

  private fun ImageLimitsView.fields() =
    listOf(meter, summary, current, maximum, gp, credit, resetCost)

  @Test
  fun aClickRefreshesThenShowsTheLimitsAsRustReadsThem() {
    val shown =
      AvatarController(
        limits = limits,
        showLimits = { steps += "show" },
        confirmSignIn = { steps += "confirm" },
        showFailure = { steps += "failure ${it.message}" },
      )
    val view = runBlocking {
      shown.tapped()
      awaitView()
    }
    assertEquals(listOf(true, LimitsSummary.COUNT, 120, 5_000, 1_200, 30, 40), view.fields())
    assertEquals(setOf("fetch", "show"), steps.toSet())
  }

  @Test
  fun aFailedLoadShowsItsTextAndTheNextRefreshDropsItFirst() {
    failing = "fetch"
    val pending = CompletableDeferred<HomeParser.Result>()
    runBlocking {
      limits.refresh()
      assertEquals(Option(Either.Left("fetch")), awaitAnswer { it.isSome() })
      failing = null
      loads += pending
      limits.refresh()
      awaitAnswer { it.isNone() }
      pending.complete(counted())
      awaitView()
    }
    assertEquals(listOf("fetch", "fetch"), steps)
  }

  @Test
  fun aRefreshKeepsShownLimitsWhileLoading() {
    val pending = CompletableDeferred<HomeParser.Result>()
    runBlocking {
      limits.refresh()
      val first = awaitView()
      loads += pending
      limits.refresh()
      withTimeout(TIMEOUT) { while (steps.size < 2) delay(10) }
      delay(100)
      assertEquals(first, limits.answer.value.view)
      pending.complete(counted())
      awaitAnswer { it.view != null && it.view !== first }
    }
  }

  @Test
  fun eachLoadIsANewAnswerEvenWithTheSameNumbers() {
    runBlocking {
      limits.refresh()
      val first = awaitView()
      limits.refresh()
      val second = checkNotNull(awaitAnswer { it.view != null && it.view !== first }.view)
      assertEquals(first.fields(), second.fields())
      assertNotEquals(first, second)
    }
  }

  @Test
  fun theResetDropsTheLimitsResetsAndRefreshes() {
    runBlocking {
      controller.resetTapped()
      awaitView()
    }
    assertEquals(listOf("reset", "fetch"), steps)
  }

  @Test
  fun aFailedResetIsShownAndDoesNotRefresh() {
    failing = "reset"
    runBlocking {
      limits.refresh()
      awaitView()
      steps.clear()
      controller.resetTapped()
      awaitAnswer { it.isNone() }
    }
    assertEquals(listOf("reset", "failure reset"), steps)
  }

  @Test
  fun theDialogsResetButtonRunsTheReset() {
    runBlocking {
      controller.tapped()
      withTimeout(TIMEOUT) { while ("reset" !in steps) delay(10) }
      awaitView()
    }
    assertTrue(steps.containsAll(listOf("show", "reset")))
    assertTrue(steps.indexOf("show") < steps.indexOf("reset"))
  }

  @Test
  fun aCancelledResetEndsQuietly() {
    val cancelling =
      AvatarController(
        limits =
          ImageLimits(
            ImageLimitsWire::nativeCall,
            object : AccountSources by sources {
              override suspend fun resetLimits() {
                steps += "reset"
                throw CancellationException("left")
              }
            },
            scope,
          ),
        showLimits = {},
        confirmSignIn = {},
        showFailure = { steps += "failure ${it.message}" },
      )
    assertFailsWith<CancellationException> { runBlocking { cancelling.resetTapped() } }
    assertEquals(listOf("reset"), steps)
  }

  @Test
  fun aGuestIsAskedToSignInAndThenSignedOut() {
    runBlocking { controller.guestTapped() }
    assertEquals(listOf("confirm", "signOut"), steps)
  }

  @Test
  fun aDismissedSignInLeavesTheGuestAlone() {
    val dismissed =
      AvatarController(
        limits = limits,
        showLimits = {},
        confirmSignIn = {
          steps += "confirm"
          throw CancellationException("dismissed")
        },
        showFailure = { steps += "failure ${it.message}" },
      )
    assertFailsWith<CancellationException> { runBlocking { dismissed.guestTapped() } }
    assertEquals(listOf("confirm"), steps)
  }

  private companion object {
    const val TIMEOUT = 5_000L
  }
}
