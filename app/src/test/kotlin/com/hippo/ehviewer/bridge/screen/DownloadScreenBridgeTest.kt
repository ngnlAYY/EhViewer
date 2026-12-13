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

class DownloadScreenBridgeTest {
  private val wire = DownloadScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<DownloadScreenRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planDownloadScreen(decoded(name), wire::nativeCall)

  private fun kinds(name: String) = effects(name).map { it.kind }

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(20, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aKeptDefaultDirectoryWarnsAndOffersAResetOnlyAwayFromIt() {
    assertEquals(listOf(DownloadScreenEffectKind.CLEAR_DEFAULT_DIRECTORY), kinds("tapped"))
    assertEquals(
      listOf(DownloadScreenEffect(DownloadScreenEffectKind.WARN_NOT_EMPTY, reset = true)),
      planDownloadScreen(
        DownloadScreenRequest(action = DownloadScreenAction.DEFAULT_DIRECTORY_CLEARED, kept = true),
        wire::nativeCall,
      ),
    )
    assertEquals(
      listOf(DownloadScreenEffect(DownloadScreenEffectKind.WARN_NOT_EMPTY)),
      effects("keptAtDefault"),
    )
    for (name in listOf("cleared", "clearedAtDefault", "newLocation")) {
      assertEquals(listOf(DownloadScreenEffectKind.PICK_DIRECTORY), kinds(name), name)
    }
    assertEquals(
      listOf(
        DownloadScreenEffectKind.RELEASE_PERMISSIONS,
        DownloadScreenEffectKind.USE_DEFAULT_DIRECTORY,
      ),
      kinds("cancelledAway"),
    )
    assertEquals(emptyList(), kinds("cancelledAtDefault"))
  }

  @Test
  fun withoutAPickerOnlyOldAndroidFallsBackToTheAppDirectory() {
    val unavailable = listOf(DownloadScreenEffectKind.SHOW_CANNOT_GET_LOCATION)
    assertEquals(unavailable, kinds("pickerMissing"))
    assertEquals(
      listOf(DownloadScreenEffectKind.REQUEST_STORAGE_PERMISSION),
      kinds("pickerMissingLegacy"),
    )
    assertEquals(listOf(DownloadScreenEffectKind.USE_APP_DIRECTORY), kinds("granted"))
    assertEquals(unavailable, kinds("denied"))
    assertEquals(emptyList(), kinds("appDirectoryUsed"))
    assertEquals(unavailable, kinds("appDirectoryFailed"))
  }

  @Test
  fun aPickedTreeBecomesTheLocationOrSaysItIsUnavailable() {
    assertEquals(listOf(DownloadScreenEffectKind.USE_TREE), kinds("treePicked"))
    assertEquals(emptyList(), kinds("treeDismissed"))
    assertEquals(emptyList(), kinds("treeUsed"))
    assertEquals(listOf(DownloadScreenEffectKind.SHOW_CANNOT_GET_LOCATION), kinds("treeFailed"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrAMisshapenEffectAreRejected() {
    val request = DownloadScreenRequest(action = DownloadScreenAction.LOCATION_TAPPED)
    val expected =
      DownloadScreenPlan(
        listOf(DownloadScreenEffect(DownloadScreenEffectKind.CLEAR_DEFAULT_DIRECTORY))
      )
    fun answer(
      version: Int,
      module: String,
      plan: DownloadScreenPlan = expected,
    ): DownloadScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
    }
    assertFailsWith<IllegalArgumentException> {
      planDownloadScreen(request, answer(1, "advancedScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planDownloadScreen(request, answer(2, "downloadScreen"))
    }
    val reset =
      DownloadScreenPlan(
        listOf(DownloadScreenEffect(DownloadScreenEffectKind.PICK_DIRECTORY, reset = true))
      )
    assertFailsWith<IllegalArgumentException> {
      planDownloadScreen(request, answer(1, "downloadScreen", reset))
    }
    assertEquals(expected.effects, planDownloadScreen(request, answer(1, "downloadScreen")))
  }
}
