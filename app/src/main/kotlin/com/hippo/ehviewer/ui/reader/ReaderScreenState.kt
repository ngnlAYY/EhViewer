package com.hippo.ehviewer.ui.reader

import androidx.annotation.StringRes
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.screen.ReaderScreenAction
import com.hippo.ehviewer.bridge.screen.ReaderScreenCall
import com.hippo.ehviewer.bridge.screen.ReaderScreenEffect
import com.hippo.ehviewer.bridge.screen.ReaderScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeReaderScreen
import com.hippo.ehviewer.bridge.screen.planReaderScreen

/** The navigation overlay's settings; tests provide fakes. */
internal interface OverlaySettings {
  /** Whether the user is new to the reader. */
  val newUser: Boolean

  /** Whether the overlay shows on every start. */
  val onStart: Boolean

  /** Forgets that the user is new. */
  fun forgetNewUser()
}

/** The overlay's settings in `Settings`. */
internal object AppOverlaySettings : OverlaySettings {
  override val newUser
    get() = Settings.showNavigationOverlayNewUser.value

  override val onStart
    get() = Settings.showNavigationOverlayOnStart.value

  override fun forgetNewUser() {
    Settings.showNavigationOverlayNewUser.value = false
  }
}

/**
 * Runs the steps Rust (`eh_domain::screen::reader`) returns for the reader's first pages and an
 * archive's password. It decides nothing: each method reports what happened, and each effect does
 * only the part that needs Android. The password itself never reaches Rust.
 */
internal class ReaderController(private val call: ReaderScreenCall = nativeReaderScreen) {
  /** The first pages show: forgets a new user and answers whether the overlay shows. */
  fun opened(settings: OverlaySettings): Boolean {
    var overlay = false
    plan(
        ReaderScreenRequest(
          action = ReaderScreenAction.OPENED,
          newUser = settings.newUser,
          onStart = settings.onStart,
        )
      )
      .forEach { effect ->
        when (effect) {
          ReaderScreenEffect.SHOW_OVERLAY -> overlay = true
          ReaderScreenEffect.FORGET_NEW_USER -> settings.forgetNewUser()
          else -> unexpected(effect)
        }
      }
    return overlay
  }

  /**
   * The password dialog's button: lets the archive [tryPassword] unless it is blank, and answers
   * what the dialog says instead of closing, or null once the archive accepted it.
   */
  @StringRes
  fun passwordEntered(password: String, tryPassword: (String) -> Boolean): Int? {
    var rejection: Int? = null
    plan(
        ReaderScreenRequest(
          action = ReaderScreenAction.PASSWORD_ENTERED,
          blank = password.isBlank(),
        )
      )
      .forEach { effect ->
        when (effect) {
          ReaderScreenEffect.REJECT_EMPTY -> rejection = R.string.passwd_cannot_be_empty
          ReaderScreenEffect.TRY_PASSWORD -> rejection = tried(tryPassword(password))
          else -> unexpected(effect)
        }
      }
    return rejection
  }

  /** The password dialog was dismissed. */
  fun passwordDismissed(leave: () -> Unit) =
    plan(ReaderScreenRequest(action = ReaderScreenAction.PASSWORD_DISMISSED)).forEach { effect ->
      when (effect) {
        ReaderScreenEffect.LEAVE -> leave()
        else -> unexpected(effect)
      }
    }

  @StringRes
  private fun tried(accepted: Boolean): Int? {
    var rejection: Int? = null
    plan(ReaderScreenRequest(action = ReaderScreenAction.PASSWORD_TRIED, accepted = accepted))
      .forEach { effect ->
        when (effect) {
          ReaderScreenEffect.REJECT_WRONG -> rejection = R.string.passwd_wrong
          else -> unexpected(effect)
        }
      }
    return rejection
  }

  private fun plan(request: ReaderScreenRequest) = planReaderScreen(request, call)

  private fun unexpected(effect: ReaderScreenEffect): Nothing = error("Unexpected effect $effect")
}
