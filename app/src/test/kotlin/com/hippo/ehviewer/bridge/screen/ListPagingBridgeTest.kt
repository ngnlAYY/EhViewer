package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.ListPagingEffect.GO_TO_PAGE
import com.hippo.ehviewer.bridge.screen.ListPagingEffect.INDEX_AFTER
import com.hippo.ehviewer.bridge.screen.ListPagingEffect.INDEX_BEFORE
import com.hippo.ehviewer.bridge.screen.ListPagingEffect.LOAD_LINKED_PAGE
import com.hippo.ehviewer.bridge.screen.ListPagingEffect.LOAD_NUMBERED_PAGE
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ListPagingBridgeTest {
  private val wire = ListPagingWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<ListPagingRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planListPaging(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(12, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val append = ListPagingRequest(load = ListLoad.APPEND, keyed = true)
    assertEquals(wire.request("append"), rustCbor.encodeToByteArray(append).hex())
    val first = ListPagingRequest(load = ListLoad.REFRESH, numbered = true)
    assertEquals(wire.request("firstNumbered"), rustCbor.encodeToByteArray(first).hex())
  }

  @Test
  fun aToplistGoesToThePageItsKeyNumbers() {
    for (name in listOf("refreshNumbered", "prependNumbered", "appendNumbered")) {
      assertEquals(listOf(GO_TO_PAGE, LOAD_NUMBERED_PAGE), effects(name), name)
    }
    assertEquals(listOf(LOAD_NUMBERED_PAGE), effects("firstNumbered"))
  }

  @Test
  fun aLinkedListMovesBeforeOrAfterTheKey() {
    assertEquals(listOf(INDEX_BEFORE, LOAD_LINKED_PAGE), effects("prepend"))
    assertEquals(listOf(INDEX_AFTER, LOAD_LINKED_PAGE), effects("append"))
    assertEquals(listOf(INDEX_BEFORE, LOAD_LINKED_PAGE), effects("refreshKeyed"))
    assertEquals(listOf(LOAD_LINKED_PAGE), effects("first"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "keylessPrepend", "keylessAppend", "keylessNumbered")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = ListPagingRequest(load = ListLoad.APPEND, keyed = true)
    fun answer(
      version: Int,
      module: String,
      effects: List<ListPagingEffect> = listOf(INDEX_AFTER, LOAD_LINKED_PAGE),
    ): ListPagingCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, ListPagingPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> { planListPaging(request, answer(1, "galleryList")) }
    assertFailsWith<IllegalArgumentException> { planListPaging(request, answer(2, "listPaging")) }
    assertFailsWith<IllegalArgumentException> {
      planListPaging(request, answer(1, "listPaging", listOf(INDEX_AFTER, INDEX_AFTER)))
    }
    assertEquals(
      listOf(INDEX_AFTER, LOAD_LINKED_PAGE),
      planListPaging(request, answer(1, "listPaging")),
    )
  }
}
