package com.hippo.ehviewer.ui.reader

import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.bridge.screen.ReaderScreenWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The reader's first pages and an archive's password without `Settings` or an archive: every Rust
 * answer comes from `reader_screen_wire.tsv`, and the fakes record each step.
 */
class ReaderControllerTest {
  private val steps = mutableListOf<String>()
  private val controller = ReaderController(ReaderScreenWire::nativeCall)

  private fun settings(newUser: Boolean, onStart: Boolean) =
    object : OverlaySettings {
      override val newUser = newUser
      override val onStart = onStart

      override fun forgetNewUser() {
        steps += "forget"
      }
    }

  private fun tryPassword(password: String): Boolean {
    steps += "try $password"
    return password == "secret"
  }

  @Test
  fun aNewUserSeesTheOverlayOnceAndIsForgotten() {
    assertTrue(controller.opened(settings(newUser = true, onStart = false)))
    assertEquals(listOf("forget"), steps)
  }

  @Test
  fun theOverlayOnEveryStartLeavesTheNewUserFlagAlone() {
    assertTrue(controller.opened(settings(newUser = false, onStart = true)))
    assertTrue(controller.opened(settings(newUser = true, onStart = true)))
    assertEquals(listOf("forget"), steps)
  }

  @Test
  fun withoutEitherSettingTheOverlayStaysHidden() {
    assertFalse(controller.opened(settings(newUser = false, onStart = false)))
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aBlankPasswordIsRejectedBeforeTheArchiveTriesIt() {
    for (blank in listOf("", "  ")) {
      assertEquals(
        R.string.passwd_cannot_be_empty,
        controller.passwordEntered(blank, ::tryPassword),
      )
    }
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aWrongPasswordIsRejectedAfterTheArchiveTriedIt() {
    assertEquals(R.string.passwd_wrong, controller.passwordEntered("wrong", ::tryPassword))
    assertEquals(listOf("try wrong"), steps)
  }

  @Test
  fun anAcceptedPasswordClosesTheDialog() {
    assertNull(controller.passwordEntered("secret", ::tryPassword))
    assertEquals(listOf("try secret"), steps)
  }

  @Test
  fun aDismissedPasswordLeavesTheReader() {
    controller.passwordDismissed { steps += "leave" }
    assertEquals(listOf("leave"), steps)
  }
}
