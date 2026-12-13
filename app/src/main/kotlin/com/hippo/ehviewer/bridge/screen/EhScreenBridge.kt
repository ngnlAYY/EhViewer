@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** What happened on the EH settings screen, or to an effect Android ran. */
@Serializable
internal enum class EhScreenAction {
  /** The default favourites row shows the stored slot. */
  @SerialName("favSlotShown") FAV_SLOT_SHOWN,

  /** The account row, with whether ExHentai's cookie is set. */
  @SerialName("accountTapped") ACCOUNT_TAPPED,

  /** The user confirmed signing out. */
  @SerialName("signOutConfirmed") SIGN_OUT_CONFIRMED,

  /** The dialog's button that clears ExHentai's cookie. */
  @SerialName("igneousCleared") IGNEOUS_CLEARED,

  /** The default favourites row, with the stored slot and whether the user is signed in. */
  @SerialName("favSlotTapped") FAV_SLOT_TAPPED,

  /** The favourites picker's row. */
  @SerialName("favSlotPicked") FAV_SLOT_PICKED,

  /** The news time row, with the stored time. */
  @SerialName("newsTimeTapped") NEWS_TIME_TAPPED,

  /** The picked hour and minute. */
  @SerialName("newsTimePicked") NEWS_TIME_PICKED,
}

/**
 * V1 request: the stored default favourites [slot], whether the user is [signedIn], whether
 * ExHentai's cookie is set ([igneous]), the picked row's [index], the stored news time in
 * [secondOfDay] and the picked [hour] and [minute]. Each action carries only the fields it reads;
 * the cookies themselves stay in Android.
 */
@Serializable
internal class EhScreenRequest(
  @EncodeDefault val version: Int = 1,
  val action: EhScreenAction,
  val slot: Int? = null,
  val signedIn: Boolean = false,
  val igneous: Boolean = false,
  val index: Int? = null,
  val secondOfDay: Int? = null,
  val hour: Int? = null,
  val minute: Int? = null,
)

/** What the default favourites row's summary says. */
@Serializable
internal enum class FavSlotSummaryKind {
  /** Local favourites. */
  @SerialName("local") LOCAL,

  /** The name of the cloud slot. */
  @SerialName("slot") SLOT,

  /** The warning about favourite notes, for any other slot, "disabled" included. */
  @SerialName("warning") WARNING,
}

/** The default favourites row's summary: what it says and, for a cloud slot, which [slot]. */
@Serializable
internal data class FavSlotSummary(val kind: FavSlotSummaryKind, val slot: Int? = null) {
  /** Whether it names a slot exactly when its kind does. */
  val hasValidShape
    get() = (kind == FavSlotSummaryKind.SLOT) == (slot != null)
}

/** What Android runs. */
@Serializable
internal enum class EhScreenEffectKind {
  /**
   * Ask whether to sign out, showing the identity cookies, with the button that clears ExHentai's
   * cookie when asked; report [EhScreenAction.SIGN_OUT_CONFIRMED] or
   * [EhScreenAction.IGNEOUS_CLEARED].
   */
  @SerialName("confirmSignOut") CONFIRM_SIGN_OUT,

  /** Sign out. */
  @SerialName("signOut") SIGN_OUT,

  /** Clear ExHentai's cookie. */
  @SerialName("clearIgneous") CLEAR_IGNEOUS,

  /**
   * Pick from "disabled", local favourites and the first cloud slots, one row checked; report
   * [EhScreenAction.FAV_SLOT_PICKED].
   */
  @SerialName("pickFavSlot") PICK_FAV_SLOT,

  /** Store the default favourites slot. */
  @SerialName("storeFavSlot") STORE_FAV_SLOT,

  /** Pick a time, starting at an hour and a minute; report [EhScreenAction.NEWS_TIME_PICKED]. */
  @SerialName("pickNewsTime") PICK_NEWS_TIME,

  /** Store the news time. */
  @SerialName("storeNewsTime") STORE_NEWS_TIME,
}

/**
 * One effect: whether to offer clearing ExHentai's cookie ([clearIgneous]), how many cloud slots
 * the picker lists ([favorites]) and its checked row ([selected]), the [slot] to store, the
 * picker's starting [hour] and [minute], and the time to store in [secondOfDay].
 */
@Serializable
internal data class EhScreenEffect(
  val kind: EhScreenEffectKind,
  val clearIgneous: Boolean = false,
  val favorites: Int? = null,
  val selected: Int? = null,
  val slot: Int? = null,
  val hour: Int? = null,
  val minute: Int? = null,
  val secondOfDay: Int? = null,
) {
  /** Whether it carries exactly the fields its kind reads. */
  val hasValidShape: Boolean
    get() {
      val present = listOf(favorites, selected, slot, hour, minute, secondOfDay).map { it != null }
      val expected =
        when (kind) {
          EhScreenEffectKind.CONFIRM_SIGN_OUT,
          EhScreenEffectKind.SIGN_OUT,
          EhScreenEffectKind.CLEAR_IGNEOUS -> listOf(false, false, false, false, false, false)
          EhScreenEffectKind.PICK_FAV_SLOT -> listOf(true, true, false, false, false, false)
          EhScreenEffectKind.STORE_FAV_SLOT -> listOf(false, false, true, false, false, false)
          EhScreenEffectKind.PICK_NEWS_TIME -> listOf(false, false, false, true, true, false)
          EhScreenEffectKind.STORE_NEWS_TIME -> listOf(false, false, false, false, false, true)
        }
      return (kind == EhScreenEffectKind.CONFIRM_SIGN_OUT || !clearIgneous) && present == expected
    }
}

/** V1 answer: the default favourites row's summary, when asked, and the effects to run in order. */
@Serializable
internal class EhScreenPlan(
  val favSlot: FavSlotSummary? = null,
  val effects: List<EhScreenEffect> = emptyList(),
)

/** The V1 native call. */
internal typealias EhScreenCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::eh_settings` operation. */
internal val nativeEhScreen: EhScreenCall = ::nativeEhScreenV1

/** Applies one action and validates the answer's envelope, summary and effect shapes. */
internal fun planEhScreen(
  request: EhScreenRequest,
  nativeCall: EhScreenCall = nativeEhScreen,
): EhScreenPlan {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<EhScreenPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "EhScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "ehScreen") {
    "Unexpected EH screen contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing EH screen payload" }
  require(plan.favSlot?.hasValidShape != false && plan.effects.all { it.hasValidShape }) {
    "Invalid EH screen answer"
  }
  return plan
}

/** V1 `eh_domain::screen::eh_settings` operation. */
private external fun nativeEhScreenV1(request: ByteBuffer, size: Int): ByteArray
