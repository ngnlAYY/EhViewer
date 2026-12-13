package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.client.parser.Funds
import com.hippo.ehviewer.client.parser.Limits
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ImageLimitsBridgeTest {
  private val wire = ImageLimitsWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<ImageLimitsRequest>(decodeHex(wire.request(name)))

  private fun plan(name: String) = planImageLimits(decoded(name), wire::nativeCall)

  private fun effects(name: String) = plan(name).effects

  private fun ImageLimitsView.fields() =
    listOf(meter, summary, current, maximum, gp, credit, resetCost)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(10, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val counted =
      ImageLimitsRequest(
        action = ImageLimitsAction.FETCHED,
        limits = Limits(120, 5_000, 40),
        funds = Funds(1_200, 30),
      )
    assertEquals(wire.request("counted"), rustCbor.encodeToByteArray(counted).hex())
  }

  @Test
  fun aSignedInClickRefreshesAndShowsTheLimits() {
    val plan = plan("tapped")
    assertEquals(
      listOf(ImageLimitsEffectKind.REFRESH_LIMITS, ImageLimitsEffectKind.SHOW_LIMITS),
      plan.effects,
    )
    assertNull(plan.view)
  }

  @Test
  fun aRefreshDropsOnlyAFailureBeforeLoading() {
    assertEquals(listOf(ImageLimitsEffectKind.FETCH_LIMITS), effects("refresh"))
    assertEquals(
      listOf(ImageLimitsEffectKind.CLEAR_LIMITS, ImageLimitsEffectKind.FETCH_LIMITS),
      effects("refreshFailed"),
    )
  }

  @Test
  fun theDialogReadsTheMaximumAndTheResetCost() {
    val counted = plan("counted")
    assertEquals(emptyList(), counted.effects)
    assertEquals(
      listOf(true, LimitsSummary.COUNT, 120, 5_000, 1_200, 30, 40),
      checkNotNull(counted.view).fields(),
    )
    assertEquals(
      listOf(false, LimitsSummary.RESTRICTED, 0, -1, 1_200, 30, null),
      checkNotNull(plan("restricted").view).fields(),
    )
    assertEquals(
      listOf(false, LimitsSummary.NORMAL, 0, 0, 1_200, 30, null),
      checkNotNull(plan("normal").view).fields(),
    )
  }

  @Test
  fun theResetAndTheGuestButtonRunTheirSteps() {
    assertEquals(
      listOf(
        ImageLimitsEffectKind.CLEAR_LIMITS,
        ImageLimitsEffectKind.RESET_LIMITS,
        ImageLimitsEffectKind.REFRESH_LIMITS,
      ),
      effects("reset"),
    )
    assertEquals(
      listOf(ImageLimitsEffectKind.CONFIRM_SIGN_IN, ImageLimitsEffectKind.SIGN_OUT),
      effects("guestTapped"),
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { plan(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrAMisshapenViewAreRejected() {
    val tapped = ImageLimitsRequest(action = ImageLimitsAction.TAPPED)
    val fetched = decoded("counted")
    val expected = ImageLimitsPlan(listOf(ImageLimitsEffectKind.REFRESH_LIMITS))
    fun view(meter: Boolean = true, summary: LimitsSummary = LimitsSummary.COUNT, cost: Int? = 40) =
      ImageLimitsView(meter, summary, 1, 2, 3, 4, cost)
    fun answer(
      version: Int,
      module: String,
      plan: ImageLimitsPlan = expected,
    ): ImageLimitsCall = { _, _ -> rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan)) }
    assertFailsWith<IllegalArgumentException> {
      planImageLimits(tapped, answer(1, "downloadScreen"))
    }
    assertFailsWith<IllegalArgumentException> { planImageLimits(tapped, answer(2, "imageLimits")) }
    val misshapen =
      listOf(
        tapped to ImageLimitsPlan(emptyList(), view()),
        fetched to ImageLimitsPlan(emptyList()),
        fetched to ImageLimitsPlan(emptyList(), view(summary = LimitsSummary.NORMAL)),
        fetched to ImageLimitsPlan(emptyList(), view(cost = 0)),
      )
    for ((request, plan) in misshapen) {
      assertFailsWith<IllegalArgumentException> {
        planImageLimits(request, answer(1, "imageLimits", plan))
      }
    }
    assertEquals(expected.effects, planImageLimits(tapped, answer(1, "imageLimits")).effects)
    val shown =
      planImageLimits(fetched, answer(1, "imageLimits", ImageLimitsPlan(emptyList(), view())))
    assertEquals(
      listOf(true, LimitsSummary.COUNT, 1, 2, 3, 4, 40),
      checkNotNull(shown.view).fields(),
    )
  }
}
