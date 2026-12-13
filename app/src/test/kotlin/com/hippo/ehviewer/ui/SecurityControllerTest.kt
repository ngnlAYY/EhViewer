package com.hippo.ehviewer.ui

import com.hippo.ehviewer.bridge.screen.SecurityScreenWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The interactions the screenshots cannot show: authentications, their results and the lock that
 * closes again after the delay. Every Rust answer comes from `security_screen_wire.tsv`, and the
 * clock reads what each step sets.
 */
class SecurityControllerTest {
  private val log = mutableListOf<String>()
  private var time = T0

  private fun controller(security: Boolean): Pair<SecurityScreenModel, SecurityController> {
    val model = SecurityScreenModel.start(SecurityScreenWire::nativeCall, security, time)
    return model to
      SecurityController(
        model = model,
        now = { time },
        launchAuthentication = { log += "authenticate" },
        reportError = { log += "error" },
      )
  }

  @Test
  fun focusStartsOneAuthenticationAtATimeAndAFailureReportsAnError() {
    val (model, controller) = controller(security = true)
    assertTrue(model.view.locked)
    controller.windowFocused()
    controller.windowFocused()
    controller.authenticationFinished(succeeded = false)
    assertTrue(model.view.locked)
    controller.windowFocused()
    controller.authenticationFinished(succeeded = true)
    assertFalse(model.view.locked)
    assertEquals(listOf("authenticate", "error", "authenticate"), log)
  }

  @Test
  fun theLockClosesOnResumeOnlyAfterLongerThanTheDelay() {
    val (model, controller) = controller(security = true)
    controller.windowFocused()
    controller.windowFocused()
    controller.authenticationFinished(succeeded = false)
    controller.windowFocused()
    controller.authenticationFinished(succeeded = true)
    val left = T0 + 10 * SECOND
    at(left) { controller.paused() }
    at(left + MINUTE) { controller.resumed(security = true, delayMinutes = 1) }
    assertFalse(model.view.locked)
    at(left + MINUTE) { controller.paused() }
    at(left + 2 * MINUTE + 1) { controller.resumed(security = true, delayMinutes = 1) }
    assertTrue(model.view.locked)
    // A closed lock keeps its leave time, and disabling the preference does not open it.
    at(left + 3 * MINUTE) { controller.paused() }
    at(left + 4 * MINUTE) { controller.resumed(security = false, delayMinutes = 0) }
    assertTrue(model.view.locked)
    assertEquals(listOf("authenticate", "error", "authenticate"), log)
  }

  @Test
  fun aDisabledLockClosesOnceThePreferenceIsEnabled() {
    val (model, controller) = controller(security = false)
    assertFalse(model.view.locked)
    at(T0 + SECOND) { controller.resumed(security = false, delayMinutes = 0) }
    assertFalse(model.view.locked)
    at(T0 + 2 * SECOND) { controller.paused() }
    at(T0 + 3 * SECOND) { controller.resumed(security = true, delayMinutes = 0) }
    assertTrue(model.view.locked)
    assertEquals(emptyList(), log)
  }

  private fun at(now: Long, step: () -> Unit) {
    time = now
    step()
  }

  private companion object {
    const val SECOND = 1_000_000_000L
    const val MINUTE = 60 * SECOND
    const val T0 = SECOND
  }
}
