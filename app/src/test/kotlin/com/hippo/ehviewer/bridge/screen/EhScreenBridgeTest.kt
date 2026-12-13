package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class EhScreenBridgeTest {
  private val wire = EhScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<EhScreenRequest>(decodeHex(wire.request(name)))

  private fun plan(request: EhScreenRequest, call: EhScreenCall = wire::nativeCall) =
    planEhScreen(request, call)

  private fun effect(request: EhScreenRequest) = plan(request).effects.single()

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(16, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun theSummaryNamesLocalFavouritesACloudSlotOrTheWarning() {
    fun summary(slot: Int): FavSlotSummary? {
      val plan = plan(EhScreenRequest(action = EhScreenAction.FAV_SLOT_SHOWN, slot = slot))
      assertTrue(plan.effects.isEmpty())
      return plan.favSlot
    }
    assertEquals(FavSlotSummary(FavSlotSummaryKind.LOCAL), summary(-1))
    assertEquals(FavSlotSummary(FavSlotSummaryKind.SLOT, 3), summary(3))
    assertEquals(FavSlotSummary(FavSlotSummaryKind.WARNING), summary(-2))
  }

  @Test
  fun theAccountRowOffersClearingOnlyWithExHentaisCookie() {
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.CONFIRM_SIGN_OUT, clearIgneous = true),
      effect(EhScreenRequest(action = EhScreenAction.ACCOUNT_TAPPED, igneous = true)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.CONFIRM_SIGN_OUT),
      effect(EhScreenRequest(action = EhScreenAction.ACCOUNT_TAPPED)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.SIGN_OUT),
      effect(EhScreenRequest(action = EhScreenAction.SIGN_OUT_CONFIRMED)),
    )
    val cleared = plan(EhScreenRequest(action = EhScreenAction.IGNEOUS_CLEARED))
    assertNull(cleared.favSlot)
    assertEquals(listOf(EhScreenEffect(EhScreenEffectKind.CLEAR_IGNEOUS)), cleared.effects)
  }

  @Test
  fun thePickerListsCloudSlotsOnlySignedInAndStoresTheRowMinusTwo() {
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.PICK_FAV_SLOT, favorites = 10, selected = 0),
      effect(EhScreenRequest(action = EhScreenAction.FAV_SLOT_TAPPED, slot = -2, signedIn = true)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.PICK_FAV_SLOT, favorites = 0, selected = 1),
      effect(EhScreenRequest(action = EhScreenAction.FAV_SLOT_TAPPED, slot = -1)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.STORE_FAV_SLOT, slot = 3),
      effect(EhScreenRequest(action = EhScreenAction.FAV_SLOT_PICKED, index = 5)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.STORE_FAV_SLOT, slot = -1),
      effect(EhScreenRequest(action = EhScreenAction.FAV_SLOT_PICKED, index = 1)),
    )
  }

  @Test
  fun theNewsTimeStartsAtTheStoredMinuteAndDropsTheSeconds() {
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.PICK_NEWS_TIME, hour = 8, minute = 30),
      effect(EhScreenRequest(action = EhScreenAction.NEWS_TIME_TAPPED, secondOfDay = 30615)),
    )
    assertEquals(
      EhScreenEffect(EhScreenEffectKind.STORE_NEWS_TIME, secondOfDay = 30600),
      effect(EhScreenRequest(action = EhScreenAction.NEWS_TIME_PICKED, hour = 8, minute = 30)),
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badIndex", "badTime")) {
      assertFailsWith<RustFailureException>(name) { plan(decoded(name)) }
    }
  }

  @Test
  fun answersWithAnotherContractAreRejected() {
    val request = EhScreenRequest(action = EhScreenAction.SIGN_OUT_CONFIRMED)
    val answer = EhScreenPlan(effects = listOf(EhScreenEffect(EhScreenEffectKind.SIGN_OUT)))
    fun call(version: Int, module: String): EhScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, answer))
    }
    assertFailsWith<IllegalArgumentException> { plan(request, call(1, "privacyScreen")) }
    assertFailsWith<IllegalArgumentException> { plan(request, call(2, "ehScreen")) }
    assertEquals(answer.effects, plan(request, call(1, "ehScreen")).effects)
  }

  @Test
  fun answersWithMisshapenSummariesOrEffectsAreRejected() {
    val request = EhScreenRequest(action = EhScreenAction.SIGN_OUT_CONFIRMED)
    fun call(answer: EhScreenPlan): EhScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(1, "ehScreen", answer))
    }
    for (summary in
      listOf(
        FavSlotSummary(FavSlotSummaryKind.SLOT),
        FavSlotSummary(FavSlotSummaryKind.LOCAL, 3),
      )) {
      assertFailsWith<IllegalArgumentException> { plan(request, call(EhScreenPlan(summary))) }
    }
    val effect = EhScreenEffect(EhScreenEffectKind.SIGN_OUT, clearIgneous = true)
    assertFailsWith<IllegalArgumentException> {
      plan(request, call(EhScreenPlan(effects = listOf(effect))))
    }
  }

  @Test
  fun eachEffectKindCarriesExactlyItsFields() {
    val valid =
      listOf(
        EhScreenEffect(EhScreenEffectKind.CONFIRM_SIGN_OUT, clearIgneous = true),
        EhScreenEffect(EhScreenEffectKind.SIGN_OUT),
        EhScreenEffect(EhScreenEffectKind.CLEAR_IGNEOUS),
        EhScreenEffect(EhScreenEffectKind.PICK_FAV_SLOT, favorites = 10, selected = 0),
        EhScreenEffect(EhScreenEffectKind.STORE_FAV_SLOT, slot = 3),
        EhScreenEffect(EhScreenEffectKind.PICK_NEWS_TIME, hour = 8, minute = 30),
        EhScreenEffect(EhScreenEffectKind.STORE_NEWS_TIME, secondOfDay = 30600),
      )
    assertEquals(EhScreenEffectKind.entries, valid.map { it.kind })
    assertTrue(valid.all { it.hasValidShape })
    val invalid =
      listOf(
        EhScreenEffect(EhScreenEffectKind.CONFIRM_SIGN_OUT, slot = 3),
        EhScreenEffect(EhScreenEffectKind.CLEAR_IGNEOUS, clearIgneous = true),
        EhScreenEffect(EhScreenEffectKind.PICK_FAV_SLOT, favorites = 10),
        EhScreenEffect(EhScreenEffectKind.STORE_FAV_SLOT),
        EhScreenEffect(EhScreenEffectKind.PICK_NEWS_TIME, hour = 8, secondOfDay = 30600),
        EhScreenEffect(EhScreenEffectKind.STORE_NEWS_TIME, minute = 30, secondOfDay = 30600),
      )
    invalid.forEach { assertFalse(it.hasValidShape, it.toString()) }
  }
}
