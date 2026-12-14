package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.OperationsEffect.ADD_FAVOURITE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.APPLY_CHOSEN
import com.hippo.ehviewer.bridge.screen.OperationsEffect.APPLY_PICKED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.ASK_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.ASK_NOTIFICATIONS
import com.hippo.ehviewer.bridge.screen.OperationsEffect.ASK_SLOT
import com.hippo.ehviewer.bridge.screen.OperationsEffect.CHANGE_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.CHECK_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.CONFIRM_REMOVE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.DELETE_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.OperationsEffect.DELETE_FILES
import com.hippo.ehviewer.bridge.screen.OperationsEffect.DELETE_RANGE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.FETCH_NOTE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.FORGET_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.MOVE_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_DELETE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_FAVOURITE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_MOVE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_READ
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OFFER_UNFAVOURITE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.OPEN_READER
import com.hippo.ehviewer.bridge.screen.OperationsEffect.PICK_ACTION
import com.hippo.ehviewer.bridge.screen.OperationsEffect.PICK_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.RECORD_VISIT
import com.hippo.ehviewer.bridge.screen.OperationsEffect.REMEMBER_LABEL
import com.hippo.ehviewer.bridge.screen.OperationsEffect.REMEMBER_REMOVE_FILES
import com.hippo.ehviewer.bridge.screen.OperationsEffect.REMOVE_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.OperationsEffect.REMOVE_FAVOURITE
import com.hippo.ehviewer.bridge.screen.OperationsEffect.RESUME_EXISTING
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SAY_ADDED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SAY_FAVOURITED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SAY_FAVOURITE_FAILED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SAY_UNFAVOURITED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SAY_UNFAVOURITE_FAILED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.SORT_ENTRIES
import com.hippo.ehviewer.bridge.screen.OperationsEffect.START_DOWNLOAD
import com.hippo.ehviewer.bridge.screen.OperationsEffect.START_UNLABELLED
import com.hippo.ehviewer.bridge.screen.OperationsEffect.START_WITH_DEFAULT
import com.hippo.ehviewer.bridge.screen.OperationsEffect.START_WITH_PICKED
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class CommonOperationsScreenBridgeTest {
  private val wire = CommonOperationsScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<OperationsRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planCommonOperations(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(39, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val menu =
      OperationsRequest(action = OperationsAction.MENU_OPENED, downloaded = true, favorited = true)
    assertEquals(wire.request("menuKept"), rustCbor.encodeToByteArray(menu).hex())
    val label =
      OperationsRequest(action = OperationsAction.LABEL_CHECKED, direct = true, useDefault = true)
    assertEquals(wire.request("checkedDefault"), rustCbor.encodeToByteArray(label).hex())
    val removal =
      OperationsRequest(
        action = OperationsAction.REMOVAL_CONFIRMED,
        range = true,
        removeFiles = true,
      )
    assertEquals(wire.request("confirmedFiles"), rustCbor.encodeToByteArray(removal).hex())
  }

  @Test
  fun theMenuOffersWhatSuitsTheGalleryAndEachPickStartsItsStep() {
    assertEquals(
      listOf(OFFER_READ, OFFER_DOWNLOAD, OFFER_FAVOURITE, PICK_ACTION),
      effects("menuPlain"),
    )
    assertEquals(
      listOf(OFFER_READ, OFFER_DELETE, OFFER_UNFAVOURITE, OFFER_MOVE, PICK_ACTION),
      effects("menuKept"),
    )
    assertEquals(listOf(RECORD_VISIT, OPEN_READER), effects("readPicked"))
    assertEquals(listOf(START_DOWNLOAD), effects("downloadPicked"))
    assertEquals(listOf(REMOVE_DOWNLOAD), effects("deletePicked"))
    assertEquals(listOf(ADD_FAVOURITE), effects("favouritePicked"))
    assertEquals(listOf(REMOVE_FAVOURITE), effects("unfavouritePicked"))
    assertEquals(listOf(MOVE_DOWNLOAD), effects("movePicked"))
    assertEquals(listOf(SAY_FAVOURITED), effects("favourited"))
    assertEquals(listOf(SAY_FAVOURITE_FAILED), effects("favouriteFailed"))
    assertEquals(listOf(SAY_UNFAVOURITED), effects("unfavourited"))
    assertEquals(listOf(SAY_UNFAVOURITE_FAILED), effects("unfavouriteFailed"))
  }

  @Test
  fun aDownloadResumesTheListedAndLabelsTheNew() {
    assertEquals(listOf(ASK_NOTIFICATIONS, SORT_ENTRIES), effects("downloadAsking"))
    assertEquals(listOf(SORT_ENTRIES), effects("downloadRequested"))
    assertEquals(listOf(RESUME_EXISTING, CHECK_LABEL), effects("sortedBoth"))
    assertEquals(listOf(RESUME_EXISTING, SAY_ADDED), effects("sortedExisting"))
    assertEquals(listOf(SAY_ADDED), effects("sortedNone"))
    assertEquals(listOf(START_WITH_DEFAULT, SAY_ADDED), effects("checkedDefault"))
    assertEquals(listOf(START_UNLABELLED, SAY_ADDED), effects("checkedDirect"))
    assertEquals(listOf(ASK_LABEL), effects("checkedAsk"))
    assertEquals(listOf(START_WITH_PICKED, REMEMBER_LABEL, SAY_ADDED), effects("pickedRemembered"))
    assertEquals(listOf(START_WITH_PICKED, FORGET_LABEL, SAY_ADDED), effects("pickedForgotten"))
  }

  @Test
  fun favouritesRemovalsAndMovesRunTheirSteps() {
    assertEquals(listOf(APPLY_CHOSEN), effects("favouriteChosen"))
    assertEquals(listOf(ASK_SLOT, APPLY_PICKED), effects("favouriteChooser"))
    assertEquals(listOf(FETCH_NOTE, ASK_SLOT, APPLY_PICKED), effects("favouriteNote"))
    assertEquals(listOf(CONFIRM_REMOVE), effects("removeRequested"))
    assertEquals(listOf(REMEMBER_REMOVE_FILES, DELETE_DOWNLOAD), effects("confirmedOne"))
    assertEquals(listOf(REMEMBER_REMOVE_FILES, DELETE_RANGE), effects("confirmedRange"))
    assertEquals(
      listOf(REMEMBER_REMOVE_FILES, DELETE_RANGE, DELETE_FILES),
      effects("confirmedFiles"),
    )
    assertEquals(listOf(PICK_LABEL), effects("moveRequested"))
    assertEquals(listOf(CHANGE_LABEL), effects("chosenOne"))
    assertEquals(emptyList(), effects("chosenGone"))
    assertEquals(listOf(CHANGE_LABEL), effects("chosenRange"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFact", "badFiles")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = OperationsRequest(action = OperationsAction.READ_PICKED)
    fun answer(
      version: Int,
      module: String,
      effects: List<OperationsEffect> = listOf(OPEN_READER),
    ): CommonOperationsCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, OperationsPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planCommonOperations(request, answer(1, "commonOperationsScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planCommonOperations(request, answer(2, "commonOperations"))
    }
    assertFailsWith<IllegalArgumentException> {
      planCommonOperations(request, answer(1, "commonOperations", listOf(OPEN_READER, OPEN_READER)))
    }
    assertEquals(listOf(OPEN_READER), planCommonOperations(request, answer(1, "commonOperations")))
  }
}
