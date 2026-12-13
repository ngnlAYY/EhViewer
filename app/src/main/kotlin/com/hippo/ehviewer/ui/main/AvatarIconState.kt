package com.hippo.ehviewer.ui.main

import androidx.compose.runtime.staticCompositionLocalOf
import arrow.core.Either
import arrow.core.Either.Companion.catch
import arrow.core.Option
import arrow.core.none
import arrow.core.some
import com.hippo.ehviewer.bridge.screen.ImageLimitsAction
import com.hippo.ehviewer.bridge.screen.ImageLimitsCall
import com.hippo.ehviewer.bridge.screen.ImageLimitsEffectKind
import com.hippo.ehviewer.bridge.screen.ImageLimitsPlan
import com.hippo.ehviewer.bridge.screen.ImageLimitsRequest
import com.hippo.ehviewer.bridge.screen.ImageLimitsView
import com.hippo.ehviewer.bridge.screen.nativeImageLimits
import com.hippo.ehviewer.bridge.screen.planImageLimits
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.parser.HomeParser
import com.hippo.ehviewer.client.session.sessionController
import com.hippo.ehviewer.util.displayString
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.stateIn

/** The shown image limits: none while loading, else a failure's text or what the dialog renders. */
internal typealias LimitsAnswer = Option<Either<String, ImageLimitsView>>

/** What the account button needs from the site and the session; tests provide fakes. */
internal interface AccountSources {
  /** Loads the image limits and the funds. */
  suspend fun fetchLimits(): HomeParser.Result

  /** Pays for a reset of the image limits. */
  suspend fun resetLimits()

  /** Signs out, which leads to the sign-in screen. */
  suspend fun signOut()
}

/** The app's account: the home and funds pages through [EhEngine], and the session. */
internal object AppAccountSources : AccountSources {
  override suspend fun fetchLimits() = EhEngine.getImageLimits()

  override suspend fun resetLimits() {
    EhEngine.resetImageLimits()
  }

  override suspend fun signOut() = sessionController.signOut()
}

/**
 * The image limits every account button shares, as the original's flows kept them: refreshes are
 * conflated, and each one asks Rust (`eh_domain::screen::image_limits`) whether to drop the shown
 * answer before loading; loaded limits render as Rust reads them.
 */
internal class ImageLimits(
  internal val call: ImageLimitsCall,
  internal val sources: AccountSources,
  scope: CoroutineScope,
) {
  private val refreshEvent = MutableSharedFlow<Unit>()
  private val invalidateEvent = MutableSharedFlow<Unit>()

  /** The shown answer. */
  val answer: StateFlow<LimitsAnswer> =
    refreshEvent
      .conflate()
      .mapNotNull {
        val failed = answer.value.isSome { it.isLeft() }
        var loaded: LimitsAnswer? = null
        plan(ImageLimitsRequest(action = ImageLimitsAction.REFRESH_STARTED, failed = failed))
          .effects
          .forEach { effect ->
            when (effect) {
              ImageLimitsEffectKind.CLEAR_LIMITS -> clear()
              ImageLimitsEffectKind.FETCH_LIMITS -> loaded = load()
              else -> error("Unexpected effect $effect")
            }
          }
        loaded
      }
      .let { src -> merge(src, invalidateEvent.map { none() }) }
      .stateIn(scope, SharingStarted.Eagerly, none())

  /** Asks for a refresh. */
  suspend fun refresh() = refreshEvent.emit(Unit)

  /** Drops the shown answer. */
  suspend fun clear() = invalidateEvent.emit(Unit)

  internal fun plan(request: ImageLimitsRequest): ImageLimitsPlan = planImageLimits(request, call)

  private suspend fun load(): LimitsAnswer = catch {
    val (limits, funds) = sources.fetchLimits()
    checkNotNull(
      plan(ImageLimitsRequest(action = ImageLimitsAction.FETCHED, limits = limits, funds = funds))
        .view
    )
  }
    .mapLeft { e -> e.displayString() }
    .some()
}

/** The limits the app's account buttons share, loaded on the IO dispatcher. */
internal val appImageLimits by lazy {
  ImageLimits(nativeImageLimits, AppAccountSources, CoroutineScope(Dispatchers.IO))
}

/** The shared image limits; tests provide their own with fakes. */
internal val LocalImageLimits = staticCompositionLocalOf { appImageLimits }

/**
 * Runs the steps Rust returns for one account button click. It decides nothing: each method reports
 * what happened, and each effect does only the part that needs Android.
 *
 * @param showLimits Shows the limits dialog until it is dismissed; its argument is the reset
 *   button.
 * @param confirmSignIn Asks whether to sign in; throws a cancellation when dismissed.
 * @param showFailure Shows why the reset failed.
 */
internal class AvatarController(
  private val limits: ImageLimits,
  private val showLimits: suspend (reset: suspend () -> Unit) -> Unit,
  private val confirmSignIn: suspend () -> Unit,
  private val showFailure: (Throwable) -> Unit,
) {
  /** The signed-in button was clicked. */
  suspend fun tapped() =
    run(ImageLimitsAction.TAPPED) { effect ->
      when (effect) {
        ImageLimitsEffectKind.REFRESH_LIMITS -> limits.refresh()
        ImageLimitsEffectKind.SHOW_LIMITS -> showLimits(::resetTapped)
        else -> unexpected(effect)
      }
    }

  /** The guest button was clicked. */
  suspend fun guestTapped() =
    run(ImageLimitsAction.GUEST_TAPPED) { effect ->
      when (effect) {
        ImageLimitsEffectKind.CONFIRM_SIGN_IN -> confirmSignIn()
        ImageLimitsEffectKind.SIGN_OUT -> limits.sources.signOut()
        else -> unexpected(effect)
      }
    }

  /** The dialog's reset button; a failed step shows its failure, as the original's swallowing. */
  suspend fun resetTapped() {
    try {
      run(ImageLimitsAction.RESET_TAPPED) { effect ->
        when (effect) {
          ImageLimitsEffectKind.CLEAR_LIMITS -> limits.clear()
          ImageLimitsEffectKind.RESET_LIMITS -> limits.sources.resetLimits()
          ImageLimitsEffectKind.REFRESH_LIMITS -> limits.refresh()
          else -> unexpected(effect)
        }
      }
    } catch (e: CancellationException) {
      throw e
    } catch (e: Throwable) {
      showFailure(e)
    }
  }

  private suspend inline fun run(
    action: ImageLimitsAction,
    effect: (ImageLimitsEffectKind) -> Unit,
  ) = limits.plan(ImageLimitsRequest(action = action)).effects.forEach { effect(it) }

  private fun unexpected(effect: ImageLimitsEffectKind): Nothing =
    error("Unexpected effect $effect")
}
