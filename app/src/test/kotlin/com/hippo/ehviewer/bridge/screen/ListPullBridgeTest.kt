package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.PullEffect.AWAIT_LOADS
import com.hippo.ehviewer.bridge.screen.PullEffect.HIDE_REFRESHING
import com.hippo.ehviewer.bridge.screen.PullEffect.OFFER_PULL
import com.hippo.ehviewer.bridge.screen.PullEffect.RELOAD
import com.hippo.ehviewer.bridge.screen.PullEffect.RETRY_FAILED
import com.hippo.ehviewer.bridge.screen.PullEffect.SHOW_REFRESHING
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class ListPullBridgeTest {
  private val wire = ListPullWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<PullRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planListPull(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(6, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val pulled = PullRequest(action = PullAction.PULLED, atStart = true)
    assertEquals(wire.request("pulledAtStart"), rustCbor.encodeToByteArray(pulled).hex())
  }

  @Test
  fun aPullIsOfferedOnlyOnceTheReloadSettles() {
    assertEquals(listOf(OFFER_PULL), effects("shownSettled"))
    assertEquals(emptyList(), effects("shownLoading"))
  }

  @Test
  fun aPullAtTheStartReloadsAndElsewhereRetries() {
    assertEquals(
      listOf(SHOW_REFRESHING, RELOAD, AWAIT_LOADS, HIDE_REFRESHING),
      effects("pulledAtStart"),
    )
    assertEquals(
      listOf(SHOW_REFRESHING, RETRY_FAILED, AWAIT_LOADS, HIDE_REFRESHING),
      effects("pulled"),
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFact")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = PullRequest(action = PullAction.PULL_SHOWN, settled = true)
    fun answer(
      version: Int,
      module: String,
      effects: List<PullEffect> = listOf(OFFER_PULL),
    ): ListPullCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, PullPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> { planListPull(request, answer(1, "listPaging")) }
    assertFailsWith<IllegalArgumentException> { planListPull(request, answer(2, "listPull")) }
    assertFailsWith<IllegalArgumentException> {
      planListPull(request, answer(1, "listPull", listOf(OFFER_PULL, OFFER_PULL)))
    }
    assertEquals(listOf(OFFER_PULL), planListPull(request, answer(1, "listPull")))
  }
}
