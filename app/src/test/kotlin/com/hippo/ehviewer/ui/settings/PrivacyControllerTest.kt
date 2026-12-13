package com.hippo.ehviewer.ui.settings

import com.hippo.ehviewer.bridge.screen.PrivacyScreenWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * The privacy screen's steps without the dialogs: every Rust answer comes from
 * `privacy_screen_wire.tsv`; the jobs run unconfined, so each step finishes before the next line
 * unless a fake suspends it.
 */
class PrivacyControllerTest {
  private val scope = CoroutineScope(SupervisorJob())
  private val steps = mutableListOf<String>()
  private var confirm: suspend () -> Unit = {}

  private val controller =
    PrivacyController(
      call = PrivacyScreenWire::nativeCall,
      launch = { scope.launch(Dispatchers.Unconfined, block = it) },
      confirmClear = {
        steps += "confirm"
        confirm()
      },
      clearHistory = { steps += "clear" },
      showCleared = { steps += "shown" },
    )

  @Test
  fun aConfirmedClearClearsTheHistoryBeforeShowingIt() {
    controller.clearTapped()
    assertEquals(listOf("confirm", "clear", "shown"), steps)
  }

  @Test
  fun nothingIsClearedWhileTheDialogIsOpen() {
    val pending = CompletableDeferred<Unit>()
    confirm = { pending.await() }
    controller.clearTapped()
    assertEquals(listOf("confirm"), steps)
    pending.complete(Unit)
    assertEquals(listOf("confirm", "clear", "shown"), steps)
  }

  @Test
  fun aDismissedDialogKeepsTheHistory() {
    confirm = { throw CancellationException("dismissed") }
    assertTrue(controller.clearTapped().isCancelled)
    assertEquals(listOf("confirm"), steps)
  }
}
