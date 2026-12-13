package com.hippo.ehviewer.ui.login

import androidx.compose.runtime.saveable.SaverScope
import com.hippo.ehviewer.bridge.screen.SignInScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * The interactions the screenshots cannot show: the password sign-in, its spinner and failure
 * dialog, guest mode and the links. Every Rust answer comes from `sign_in_screen_wire.tsv`; the
 * jobs run unconfined, so each step finishes before the next line unless a fake suspends it.
 */
class SignInControllerTest {
  private val scope = CoroutineScope(SupervisorJob())
  private val log = mutableListOf<String>()
  private var signIn: suspend () -> Boolean = { true }
  private var guest: suspend () -> Unit = {}
  private var dialog: suspend (Throwable) -> Unit = {}

  private val model = SignInScreenModel.start(SignInScreenWire::nativeCall)
  private val controller =
    SignInController(
      model = model,
      launch = { scope.launch(Dispatchers.Unconfined, block = it) },
      clearFocus = { log += "clearFocus" },
      signInWithPassword = {
        log += "signIn"
        signIn()
      },
      enterGuestMode = {
        log += "guest"
        guest()
      },
      awaitFailureDialog = {
        log += "dialog"
        dialog(it)
      },
      browseRegistration = { log += "register" },
      navigateToWebView = { log += "webView" },
      ui = Dispatchers.Unconfined,
    )

  @Test
  fun anAcceptedSignInKeepsTheSpinnerForTheNavigationThatFollows() {
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertEquals(listOf("clearFocus", "signIn"), log)
    assertTrue(model.view.progressIndicatorVisible)
    assertFalse(model.view.busy)
  }

  @Test
  fun aRunningSignInIgnoresAnotherSubmissionAndGuestMode() {
    val pending = CompletableDeferred<Boolean>()
    signIn = { pending.await() }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertTrue(model.view.busy)
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    controller.enterGuest()
    assertEquals(listOf("clearFocus", "signIn"), log)
    pending.complete(true)
    assertFalse(model.view.busy)
    assertTrue(model.view.progressIndicatorVisible)
  }

  @Test
  fun anObsoleteSignInHidesTheSpinner() {
    signIn = { false }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertFalse(model.view.progressIndicatorVisible)
    assertFalse(model.view.busy)
  }

  @Test
  fun aFailedSignInShowsItsErrorAndStaysBusyUntilTheDialogCloses() {
    val error = IOException("unreachable")
    signIn = { throw error }
    val closed = CompletableDeferred<Unit>()
    var shown: Throwable? = null
    dialog = {
      shown = it
      closed.await()
    }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertEquals(listOf("clearFocus", "signIn", "clearFocus", "dialog"), log)
    assertSame(error, shown)
    assertFalse(model.view.progressIndicatorVisible)
    assertTrue(model.view.busy)
    closed.complete(Unit)
    assertFalse(model.view.busy)
    signIn = { CompletableDeferred<Boolean>().await() }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertEquals("signIn", log.last())
    assertTrue(model.view.busy)
  }

  @Test
  fun aCancelledSignInReleasesTheScreenAndKeepsTheSpinner() {
    signIn = { throw CancellationException("left") }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    assertFalse(model.view.busy)
    assertTrue(model.view.progressIndicatorVisible)
  }

  @Test
  fun guestModeIsBusyUntilItsRequestEnds() {
    val pending = CompletableDeferred<Unit>()
    guest = { pending.await() }
    controller.enterGuest()
    assertEquals(listOf("guest"), log)
    assertTrue(model.view.busy)
    assertFalse(model.view.progressIndicatorVisible)
    pending.complete(Unit)
    assertFalse(model.view.busy)
  }

  @Test
  fun theLinksOnlyOpen() {
    controller.openRegistration()
    controller.openWebView()
    assertEquals(listOf("register", "webView"), log)
  }

  @Test
  fun theVisibilityButtonSwitchesTheIcon() {
    controller.togglePasswordVisibility()
    assertFalse(model.view.passwordHidden)
    controller.togglePasswordVisibility()
    assertTrue(model.view.passwordHidden)
  }

  @Test
  fun aRecreatedScreenKeepsTheSpinnerButNotTheJob() {
    signIn = { CompletableDeferred<Boolean>().await() }
    controller.submit(usernameEmpty = false, passwordEmpty = false)
    val saver = SignInScreenModel.saver(SignInScreenWire::nativeCall)
    val saved = with(saver) { SaverScope { true }.save(model) }!!
    val restored = saver.restore(saved)!!
    assertTrue(restored.view.progressIndicatorVisible)
    assertFalse(restored.view.busy)
  }
}
