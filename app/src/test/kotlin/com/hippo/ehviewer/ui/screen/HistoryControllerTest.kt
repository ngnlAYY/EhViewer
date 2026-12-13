package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.saveable.SaverScope
import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.model.BaseGalleryInfo
import com.hippo.ehviewer.bridge.screen.HistoryEmptyHint
import com.hippo.ehviewer.bridge.screen.HistoryScreenCall
import com.hippo.ehviewer.bridge.screen.HistoryScreenView
import com.hippo.ehviewer.bridge.screen.HistoryScreenWire
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * The interactions the screenshots cannot show: what each effect runs, the confirmation and the
 * swipe's wait. Every Rust answer comes from `history_screen_wire.tsv`, so a request the table
 * lacks fails; the screen's jobs run unconfined, so each step is handled before the next line
 * unless a fake suspends it.
 */
class HistoryControllerTest {
  private val errors = mutableListOf<Throwable>()
  private val scope =
    CoroutineScope(
      SupervisorJob() + Dispatchers.Unconfined + CoroutineExceptionHandler { _, e -> errors += e }
    )
  private val log = mutableListOf<String>()
  private var calls = 0
  private val call: HistoryScreenCall = { buffer, size ->
    calls++
    HistoryScreenWire.nativeCall(buffer, size)
  }
  private val model = HistoryScreenModel.start(call)
  private val confirmation = CompletableDeferred<Unit>()
  private val deletion = CompletableDeferred<Unit>()

  private fun controller(model: HistoryScreenModel = this.model) =
    HistoryController(
      model = model,
      scope = scope,
      // The list reads the model's search when it reloads.
      refreshList = { log += "refresh ${model.view.search}" },
      confirmClear = {
        log += "confirm"
        confirmation.await()
      },
      clearHistory = { log += "clear" },
      deleteGallery = {
        log += "delete ${it.gid}"
        deletion.await()
      },
    )

  @AfterTest
  fun stop() {
    scope.cancel()
    assertEquals(emptyList(), errors)
  }

  @Test
  fun aSearchRefreshesTheListWithItsKeyword() {
    val controller = controller()
    assertEquals(HistoryScreenView(emptyHint = HistoryEmptyHint.NO_HISTORY), model.view)
    controller.searchApplied("Third")
    assertEquals(HistoryScreenView("Third", HistoryEmptyHint.NO_MATCH), model.view)
    controller.searchApplied("")
    assertEquals(HistoryScreenView(emptyHint = HistoryEmptyHint.NO_HISTORY), model.view)
    assertEquals(listOf("refresh Third", "refresh null"), log)
  }

  @Test
  fun aRecreatedScreenKeepsItsKeyword() {
    controller().searchApplied("Third")
    val saver = HistoryScreenModel.saver(call)
    val saved = checkNotNull(with(saver) { SaverScope { true }.save(model) })
    val restored = checkNotNull(saver.restore(saved))
    assertEquals(HistoryScreenView("Third", HistoryEmptyHint.NO_MATCH), restored.view)
    controller(restored).searchApplied("")
    assertEquals(listOf("refresh Third", "refresh null"), log)
  }

  @Test
  fun clearingWaitsForTheConfirmation() {
    controller().clearTapped()
    assertEquals(listOf("confirm"), log)
    confirmation.complete(Unit)
    assertEquals(listOf("confirm", "clear"), log)
    assertEquals(3, calls)
  }

  @Test
  fun aDismissedConfirmationKeepsTheHistory() {
    controller().clearTapped()
    confirmation.completeExceptionally(CancellationException("dismissed"))
    assertEquals(listOf("confirm"), log)
    // Rust heard nothing after the tap.
    assertEquals(2, calls)
  }

  @Test
  fun theSwipeWaitsUntilItsGalleryLeftTheHistory() {
    val controller = controller()
    val swipe = scope.launch {
      controller.galleryDismissed(GALLERY)
      log += "swipe done"
    }
    assertEquals(listOf("delete 1001"), log)
    assertFalse(swipe.isCompleted)
    deletion.complete(Unit)
    assertEquals(listOf("delete 1001", "swipe done"), log)
  }

  private companion object {
    val GALLERY = BaseGalleryInfo(gid = 1001, token = "aaaaaaaaaa").asEntity()
  }
}
