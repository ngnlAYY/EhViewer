package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class AboutScreenBridgeTest {
  private val wire = AboutScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<AboutScreenRequest>(decodeHex(wire.request(name)))

  private fun kinds(request: AboutScreenRequest) =
    planAboutScreen(request, wire::nativeCall).effects.map { it.kind }

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(8, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun theRowChecksWhateverTheIntervalAndAFoundReleaseIsOffered() {
    assertEquals(
      listOf(AboutScreenEffect(AboutScreenEffectKind.CHECK_FOR_UPDATE, force = true)),
      planAboutScreen(AboutScreenRequest(action = AboutScreenAction.CHECK_TAPPED), wire::nativeCall)
        .effects,
    )
    assertEquals(
      listOf(AboutScreenEffectKind.CONFIRM_UPDATE),
      kinds(AboutScreenRequest(action = AboutScreenAction.CHECK_FINISHED, found = true)),
    )
    assertEquals(
      listOf(AboutScreenEffectKind.SHOW_LATEST),
      kinds(AboutScreenRequest(action = AboutScreenAction.CHECK_FINISHED)),
    )
    assertEquals(
      listOf(AboutScreenEffectKind.SHOW_FAILED),
      kinds(AboutScreenRequest(action = AboutScreenAction.FAILED)),
    )
  }

  @Test
  fun anAcceptedReleaseIsBackedUpOnlyWhenAsked() {
    assertEquals(
      listOf(
        AboutScreenEffectKind.BACKUP_DATABASE,
        AboutScreenEffectKind.DOWNLOAD_UPDATE,
        AboutScreenEffectKind.INSTALL_UPDATE,
      ),
      kinds(AboutScreenRequest(action = AboutScreenAction.UPDATE_CONFIRMED, backup = true)),
    )
    assertEquals(
      listOf(AboutScreenEffectKind.DOWNLOAD_UPDATE, AboutScreenEffectKind.INSTALL_UPDATE),
      kinds(AboutScreenRequest(action = AboutScreenAction.UPDATE_CONFIRMED)),
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFlag")) {
      assertFailsWith<RustFailureException>(name) {
        planAboutScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithAnotherContractOrAMisshapenEffectAreRejected() {
    val request = AboutScreenRequest(action = AboutScreenAction.FAILED)
    val expected = AboutScreenPlan(listOf(AboutScreenEffect(AboutScreenEffectKind.SHOW_FAILED)))
    fun answer(version: Int, module: String, plan: AboutScreenPlan = expected): AboutScreenCall =
      { _, _ ->
        rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
      }
    assertFailsWith<IllegalArgumentException> { planAboutScreen(request, answer(1, "ehScreen")) }
    assertFailsWith<IllegalArgumentException> { planAboutScreen(request, answer(2, "aboutScreen")) }
    val forced =
      AboutScreenPlan(listOf(AboutScreenEffect(AboutScreenEffectKind.SHOW_LATEST, force = true)))
    assertFailsWith<IllegalArgumentException> {
      planAboutScreen(request, answer(1, "aboutScreen", forced))
    }
    assertEquals(expected.effects, planAboutScreen(request, answer(1, "aboutScreen")).effects)
  }
}
