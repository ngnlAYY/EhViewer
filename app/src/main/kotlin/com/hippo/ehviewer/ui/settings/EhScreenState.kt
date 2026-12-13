package com.hippo.ehviewer.ui.settings

import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.EhScreenAction
import com.hippo.ehviewer.bridge.screen.EhScreenCall
import com.hippo.ehviewer.bridge.screen.EhScreenEffect
import com.hippo.ehviewer.bridge.screen.EhScreenEffectKind
import com.hippo.ehviewer.bridge.screen.EhScreenPlan
import com.hippo.ehviewer.bridge.screen.EhScreenRequest
import com.hippo.ehviewer.bridge.screen.FavSlotSummary
import com.hippo.ehviewer.bridge.screen.nativeEhScreen
import com.hippo.ehviewer.bridge.screen.planEhScreen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job

/** The library call the EH settings screen goes through; tests provide a wire table. */
internal val LocalEhScreenCall = staticCompositionLocalOf<EhScreenCall> { nativeEhScreen }

/** The identity cookies the sign out dialog shows: names and values, ExHentai's last. */
internal typealias IdentityCookies = List<Pair<String, String?>>

/**
 * Runs the effects Rust (`eh_domain::screen::eh_settings`) returns for the EH settings screen. It
 * decides nothing: each method reports what happened, and each effect does only the part that needs
 * Android. The cookies stay here; Rust hears only whether ExHentai's is set. The other rows stay
 * preference rows that `Settings` backs.
 *
 * @param launch Starts a job in the screen's scope, where the original's click handlers ran.
 * @param identityCookies Reads the identity cookies.
 * @param confirmSignOut Asks whether to sign out, showing the cookies, with the button that clears
 *   ExHentai's cookie when offered, which calls its last argument; throws a cancellation if the
 *   user does not sign out.
 * @param signOut Signs out.
 * @param clearIgneous Clears ExHentai's cookie.
 * @param pickFavSlot Picks from "disabled", local favourites and the first cloud slots, one row
 *   checked; returns the picked row or throws a cancellation.
 * @param storeFavSlot Stores the default favourites slot.
 * @param pickNewsTime Picks a time, starting at an hour and a minute; returns the picked hour and
 *   minute or throws a cancellation.
 * @param storeNewsTime Stores the news time, in seconds of the day.
 */
internal class EhSettingsController(
  private val call: EhScreenCall,
  private val launch: (suspend CoroutineScope.() -> Unit) -> Job,
  private val identityCookies: suspend () -> IdentityCookies,
  private val confirmSignOut:
    suspend (
      cookies: IdentityCookies,
      offerClearIgneous: Boolean,
      onClearIgneous: () -> Unit,
    ) -> Unit,
  private val signOut: suspend () -> Unit,
  private val clearIgneous: () -> Unit,
  private val pickFavSlot: suspend (favorites: Int, selected: Int) -> Int,
  private val storeFavSlot: (Int) -> Unit,
  private val pickNewsTime: suspend (hour: Int, minute: Int) -> Pair<Int, Int>,
  private val storeNewsTime: (Int) -> Unit,
) {
  /** What the default favourites row says for the stored [slot]. */
  fun favSlotSummary(slot: Int): FavSlotSummary =
    checkNotNull(send(EhScreenAction.FAV_SLOT_SHOWN, slot = slot).favSlot) {
      "Missing default favourites summary"
    }

  /** The account row was clicked. */
  fun accountTapped() = launch {
    val cookies = identityCookies()
    run(send(EhScreenAction.ACCOUNT_TAPPED, igneous = cookies.last().second != null), cookies)
  }

  /** The default favourites row was clicked, with the stored [slot]. */
  fun favSlotTapped(slot: Int, signedIn: Boolean) = launch {
    run(send(EhScreenAction.FAV_SLOT_TAPPED, slot = slot, signedIn = signedIn))
  }

  /** The news time row was clicked, with the stored time in [secondOfDay]. */
  fun newsTimeTapped(secondOfDay: Int) = launch {
    run(send(EhScreenAction.NEWS_TIME_TAPPED, secondOfDay = secondOfDay))
  }

  private fun send(
    action: EhScreenAction,
    slot: Int? = null,
    signedIn: Boolean = false,
    igneous: Boolean = false,
    index: Int? = null,
    secondOfDay: Int? = null,
    hour: Int? = null,
    minute: Int? = null,
  ): EhScreenPlan =
    planEhScreen(
      EhScreenRequest(
        action = action,
        slot = slot,
        signedIn = signedIn,
        igneous = igneous,
        index = index,
        secondOfDay = secondOfDay,
        hour = hour,
        minute = minute,
      ),
      call,
    )

  private suspend fun run(plan: EhScreenPlan, cookies: IdentityCookies = emptyList()) {
    plan.effects.forEach { effect ->
      when (effect.kind) {
        EhScreenEffectKind.CONFIRM_SIGN_OUT -> {
          confirmSignOut(cookies, effect.clearIgneous) {
            send(EhScreenAction.IGNEOUS_CLEARED).effects.forEach(::store)
          }
          run(send(EhScreenAction.SIGN_OUT_CONFIRMED))
        }
        EhScreenEffectKind.SIGN_OUT -> signOut()
        EhScreenEffectKind.PICK_FAV_SLOT -> {
          val index = pickFavSlot(effect.favorites!!, effect.selected!!)
          run(send(EhScreenAction.FAV_SLOT_PICKED, index = index))
        }
        EhScreenEffectKind.PICK_NEWS_TIME -> {
          val (hour, minute) = pickNewsTime(effect.hour!!, effect.minute!!)
          run(send(EhScreenAction.NEWS_TIME_PICKED, hour = hour, minute = minute))
        }
        else -> store(effect)
      }
    }
  }

  /** Runs an effect that needs no job: the dialog's button runs one outside it. */
  private fun store(effect: EhScreenEffect) {
    when (effect.kind) {
      EhScreenEffectKind.CLEAR_IGNEOUS -> clearIgneous()
      EhScreenEffectKind.STORE_FAV_SLOT -> storeFavSlot(effect.slot!!)
      EhScreenEffectKind.STORE_NEWS_TIME -> storeNewsTime(effect.secondOfDay!!)
      else -> error("${effect.kind} needs a job")
    }
  }
}
