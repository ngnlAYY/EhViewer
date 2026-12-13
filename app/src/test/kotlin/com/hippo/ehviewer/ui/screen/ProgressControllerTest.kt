package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.saveable.SaverScope
import com.hippo.ehviewer.bridge.screen.ProgressScreenAction
import com.hippo.ehviewer.bridge.screen.ProgressScreenOutcome
import com.hippo.ehviewer.bridge.screen.ProgressScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * The interactions the screenshots cannot show: the token request, how it ends, and recreation.
 * Every Rust answer comes from `progress_screen_wire.tsv`; the jobs run unconfined, so each step
 * finishes before the next line unless a fake suspends it.
 */
class ProgressControllerTest {
  private val scope = CoroutineScope(SupervisorJob())
  private var requests = 0
  private var request: suspend () -> String = { "unused" }
  private var text: (Throwable) -> String = { it.message!! }
  private val opened = mutableListOf<String>()

  private fun model(gid: Long = GID, token: String = TOKEN, page: Int = PAGE) =
    ProgressScreenModel.start(ProgressScreenWire::nativeCall, gid, token, page)

  private fun controller(model: ProgressScreenModel) =
    ProgressController(
      model = model,
      launch = { scope.launch(Dispatchers.Unconfined, block = it) },
      requestToken = {
        requests++
        request()
      },
      describe = { text(it) },
      openGallery = { opened += it },
    )

  private fun recreate(model: ProgressScreenModel): ProgressScreenModel {
    val saver = ProgressScreenModel.saver(ProgressScreenWire::nativeCall)
    return saver.restore(with(saver) { SaverScope { true }.save(model) }!!)!!
  }

  @Test
  fun anInvalidLinkShowsTheErrorAndAClickChecksAgain() {
    val model = model(gid = -1L)
    val controller = controller(model)
    controller.launched(WRONG)
    assertEquals(WRONG, model.view.error)
    controller.retry(WRONG)
    assertEquals(WRONG, model.view.error)
    assertEquals(0, requests)
  }

  @Test
  fun eachInvalidArgumentShowsTheError() {
    for (model in listOf(model(token = "invalid"), model(page = -1))) {
      controller(model).launched(WRONG)
      assertEquals(WRONG, model.view.error)
    }
    assertEquals(0, requests)
  }

  @Test
  fun aTokenOpensTheGallery() {
    val pending = CompletableDeferred<String>()
    request = { pending.await() }
    val model = model()
    controller(model).launched(WRONG)
    assertEquals(1, requests)
    assertNull(model.view.error)
    pending.complete("abcdef")
    assertEquals(listOf("abcdef"), opened)
    assertNull(model.view.error)
  }

  @Test
  fun aFailureShowsItsTextAndAClickAsksAgain() {
    request = { throw IOException(FAILURE) }
    val model = model()
    val controller = controller(model)
    controller.launched(WRONG)
    assertEquals(FAILURE, model.view.error)
    request = { CompletableDeferred<String>().await() }
    controller.retry(WRONG)
    assertEquals(2, requests)
    assertNull(model.view.error)
    // Leaving the composition cancels the request, which Rust hears about.
    scope.cancel()
    assertNull(model.view.error)
    assertTrue(opened.isEmpty())
  }

  @Test
  fun aBlankFailureLeavesTheSpinnerEvenAfterRecreation() {
    request = { throw IOException("blank") }
    text = { " " }
    val model = model()
    val controller = controller(model)
    controller.launched(WRONG)
    assertNull(model.view.error)
    controller.retry(WRONG)
    val restored = recreate(model)
    controller(restored).launched(WRONG)
    assertNull(restored.view.error)
    assertEquals(1, requests)
  }

  @Test
  fun anEmptyFailureAsksAgainOnlyAfterRecreation() {
    request = { throw IOException("empty") }
    text = { "" }
    val model = model()
    controller(model).launched(WRONG)
    assertNull(model.view.error)
    request = { CompletableDeferred<String>().await() }
    val restored = recreate(model)
    controller(restored).launched(WRONG)
    assertEquals(2, requests)
  }

  @Test
  fun aCancelledRequestChangesNothing() {
    request = { throw CancellationException("left") }
    val model = model()
    controller(model).launched(WRONG)
    assertNull(model.view.error)
    assertTrue(opened.isEmpty())
  }

  @Test
  fun aRecreatedScreenAsksAgainAndIgnoresTheOldRequest() {
    val first = CompletableDeferred<String>()
    request = { first.await() }
    val model = model()
    controller(model).launched(WRONG)
    val restored = recreate(model)
    val second = CompletableDeferred<String>()
    request = { second.await() }
    controller(restored).launched(WRONG)
    assertEquals(2, requests)
    // The old composition's request is not the restored screen's.
    assertTrue(
      restored
        .send(
          ProgressScreenAction.TOKEN_COMPLETED,
          job = 1,
          outcome = ProgressScreenOutcome.ACCEPTED,
        )
        .isEmpty()
    )
    second.complete("fedcba")
    assertEquals(listOf("fedcba"), opened)
  }

  private companion object {
    const val GID = 2_000_000L
    const val TOKEN = "0123456789"
    const val PAGE = 3
    const val WRONG = "Something wrong happened"
    const val FAILURE = "Request failed"
  }
}
