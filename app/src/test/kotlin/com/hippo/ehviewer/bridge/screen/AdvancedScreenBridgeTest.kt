package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class AdvancedScreenBridgeTest {
  private val wire = AdvancedScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<AdvancedScreenRequest>(decodeHex(wire.request(name)))

  private fun plan(name: String) = planAdvancedScreen(decoded(name), wire::nativeCall)

  private fun kinds(name: String) = plan(name).effects.map { it.kind }

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(18, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aPickedDocumentRunsItsStepAndNothingRunsWithoutOne() {
    assertEquals(
      listOf(AdvancedScreenEffect(AdvancedScreenEffectKind.DUMP_LOG)),
      planAdvancedScreen(
          AdvancedScreenRequest(action = AdvancedScreenAction.LOG_PICKED, picked = true),
          wire::nativeCall,
        )
        .effects,
    )
    assertEquals(emptyList(), kinds("logNotPicked"))
    assertEquals(listOf(AdvancedScreenEffectKind.EXPORT_DATABASE), kinds("exportPicked"))
    assertEquals(listOf(AdvancedScreenEffectKind.IMPORT_DATABASE), kinds("importPicked"))
  }

  @Test
  fun eachStepSaysWhetherItWorked() {
    val expected =
      mapOf(
        "logDumped" to AdvancedScreenEffectKind.SHOW_LOG_DUMPED,
        "logDumpFailed" to AdvancedScreenEffectKind.SHOW_LOG_DUMP_FAILED,
        "exported" to AdvancedScreenEffectKind.SHOW_EXPORTED,
        "exportFailed" to AdvancedScreenEffectKind.SHOW_EXPORT_FAILED,
        "imported" to AdvancedScreenEffectKind.SHOW_IMPORTED,
        "importFailed" to AdvancedScreenEffectKind.SHOW_IMPORT_FAILED,
        "backupFailed" to AdvancedScreenEffectKind.SHOW_BACKUP_FAILED,
      )
    for ((name, kind) in expected) {
      val plan = plan(name)
      assertEquals(listOf(kind), plan.effects.map { it.kind }, name)
      assertNull(plan.state, name)
    }
  }

  @Test
  fun theBackupCountsEachPageAgainstTheFirstPagesTotal() {
    val start = plan("backup")
    assertEquals(listOf(AdvancedScreenEffectKind.LOAD_FAVORITES), start.effects.map { it.kind })
    assertContentEquals(decoded("firstPage").state, assertNotNull(start.state))
    val first = plan("firstPage")
    assertEquals(
      listOf(
        AdvancedScreenEffect(AdvancedScreenEffectKind.STORE_FAVORITES),
        AdvancedScreenEffect(
          AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS,
          received = 2,
          total = 5,
        ),
        AdvancedScreenEffect(AdvancedScreenEffectKind.WAIT_DOWNLOAD_DELAY),
        AdvancedScreenEffect(AdvancedScreenEffectKind.LOAD_NEXT_FAVORITES),
      ),
      first.effects,
    )
    assertContentEquals(decoded("lastPage").state, assertNotNull(first.state))
    val last = plan("lastPage")
    assertEquals(
      listOf(
        AdvancedScreenEffect(AdvancedScreenEffectKind.STORE_FAVORITES),
        AdvancedScreenEffect(
          AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS,
          received = 5,
          total = 5,
        ),
        AdvancedScreenEffect(AdvancedScreenEffectKind.SHOW_BACKUP_SUCCEEDED),
      ),
      last.effects,
    )
    assertNull(last.state)
    assertEquals(
      listOf(
        AdvancedScreenEffectKind.SHOW_BACKUP_NOTHING,
        AdvancedScreenEffectKind.SHOW_BACKUP_SUCCEEDED,
      ),
      kinds("emptyPage"),
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { plan(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrAMisshapenEffectAreRejected() {
    val request = AdvancedScreenRequest(action = AdvancedScreenAction.BACKUP_FAILED)
    val expected =
      AdvancedScreenPlan(
        effects = listOf(AdvancedScreenEffect(AdvancedScreenEffectKind.SHOW_BACKUP_FAILED))
      )
    fun answer(
      version: Int,
      module: String,
      plan: AdvancedScreenPlan = expected,
    ): AdvancedScreenCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, plan))
    }
    assertFailsWith<IllegalArgumentException> {
      planAdvancedScreen(request, answer(1, "aboutScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planAdvancedScreen(request, answer(2, "advancedScreen"))
    }
    val misshapen =
      listOf(
        AdvancedScreenEffect(AdvancedScreenEffectKind.SHOW_BACKUP_FAILED, received = 1),
        AdvancedScreenEffect(AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS, received = 1),
        AdvancedScreenEffect(AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS, total = 1),
      )
    for (effect in misshapen) {
      assertFailsWith<IllegalArgumentException>(effect.toString()) {
        planAdvancedScreen(
          request,
          answer(1, "advancedScreen", AdvancedScreenPlan(effects = listOf(effect))),
        )
      }
    }
    assertEquals(expected.effects, planAdvancedScreen(request, answer(1, "advancedScreen")).effects)
  }
}
