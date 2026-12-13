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

class ReaderScreenBridgeTest {
  private val wire = ReaderScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<ReaderScreenRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planReaderScreen(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(11, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val newUser = ReaderScreenRequest(action = ReaderScreenAction.OPENED, newUser = true)
    assertEquals(wire.request("newUser"), rustCbor.encodeToByteArray(newUser).hex())
  }

  @Test
  fun theOverlayShowsForANewUserOrOnEveryStart() {
    assertEquals(emptyList(), effects("opened"))
    val forgotten = listOf(ReaderScreenEffect.SHOW_OVERLAY, ReaderScreenEffect.FORGET_NEW_USER)
    assertEquals(forgotten, effects("newUser"))
    assertEquals(listOf(ReaderScreenEffect.SHOW_OVERLAY), effects("onStart"))
    assertEquals(forgotten, effects("newUserOnStart"))
  }

  @Test
  fun aPasswordIsRejectedWhenBlankOrWrongAndADismissalLeaves() {
    assertEquals(listOf(ReaderScreenEffect.REJECT_EMPTY), effects("blank"))
    assertEquals(listOf(ReaderScreenEffect.TRY_PASSWORD), effects("entered"))
    assertEquals(emptyList(), effects("accepted"))
    assertEquals(listOf(ReaderScreenEffect.REJECT_WRONG), effects("wrong"))
    assertEquals(listOf(ReaderScreenEffect.LEAVE), effects("dismissed"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrAnotherActionsEffectsAreRejected() {
    val opened = ReaderScreenRequest(action = ReaderScreenAction.OPENED, newUser = true)
    fun answer(
      version: Int,
      module: String,
      vararg effects: ReaderScreenEffect,
    ): ReaderScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, ReaderScreenPlan(effects.toList())))
    }
    assertFailsWith<IllegalArgumentException> {
      planReaderScreen(opened, answer(1, "imageLimits"))
    }
    assertFailsWith<IllegalArgumentException> {
      planReaderScreen(opened, answer(2, "readerScreen"))
    }
    val misshapen =
      listOf(
        opened to listOf(ReaderScreenEffect.LEAVE),
        opened to listOf(ReaderScreenEffect.SHOW_OVERLAY, ReaderScreenEffect.SHOW_OVERLAY),
        ReaderScreenRequest(action = ReaderScreenAction.PASSWORD_ENTERED) to
          listOf(ReaderScreenEffect.REJECT_WRONG),
        ReaderScreenRequest(action = ReaderScreenAction.PASSWORD_TRIED) to
          listOf(ReaderScreenEffect.TRY_PASSWORD),
        ReaderScreenRequest(action = ReaderScreenAction.PASSWORD_DISMISSED) to
          listOf(ReaderScreenEffect.FORGET_NEW_USER),
      )
    for ((request, effects) in misshapen) {
      assertFailsWith<IllegalArgumentException>(effects.toString()) {
        planReaderScreen(request, answer(1, "readerScreen", *effects.toTypedArray()))
      }
    }
    assertEquals(
      listOf(ReaderScreenEffect.SHOW_OVERLAY),
      planReaderScreen(opened, answer(1, "readerScreen", ReaderScreenEffect.SHOW_OVERLAY)),
    )
  }
}
