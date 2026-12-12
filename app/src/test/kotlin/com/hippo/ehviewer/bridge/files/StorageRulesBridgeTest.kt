package com.hippo.ehviewer.bridge.files

import com.hippo.ehviewer.bridge.*
import java.io.File
import java.nio.ByteBuffer
import kotlin.test.*
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class StorageRulesBridgeTest {
  @Test
  fun sharedGoldenMatchesExactBytesAndOneNativeCallPerPlan() {
    val input = golden("cleanup_request")
    val request = rustCbor.decodeFromByteArray<StorageRulesRequest>(input)
    val output = golden("cleanup_response")
    val expected = rustCbor.decodeFromByteArray<ApiEnvelope<StorageRulesPlan>>(output).payload!!
    var calls = 0
    val actual =
      planStorageRules(request) { buffer, size, response ->
        calls++
        assertTrue(buffer.isDirect && response.isDirect)
        assertContentEquals(input, ByteArray(size).also { buffer.duplicate().get(it) })
        response.put(output)
        output.size
      }
    assertEquals(expected, actual)
    assertEquals(1, calls)
  }

  @Test
  fun javaUtf16EncodingPreservesSurrogatesAndEndianOrder() {
    assertContentEquals(
      byteArrayOf(0, 0xd8.toByte(), 0, 0xdc.toByte(), 0, 1),
      "\uD800\uDC00\u0100".toUtf16LeBytes(),
    )
  }

  @Test
  fun malformedRequestsFailBeforeNativeEffects() {
    val bad =
      listOf(
        StorageRulesRequest(version = 2),
        StorageRulesRequest(modified = List(100_001) { 0L }),
      )
    for (request in bad) assertFailsWith<IllegalArgumentException> {
      planStorageRules(request) { _, _, _ -> fail("Malformed request entered JNI") }
    }
  }

  @Test
  fun incompleteDuplicateAndOutOfRangeDeletionPlansAreRejected() {
    val request = StorageRulesRequest(modified = listOf(3, 2, 1), maxItems = 1)
    for (indices in listOf(listOf(1), listOf(1, 1), listOf(-1, 2), listOf(1, 3))) {
      assertFailsWith<IllegalArgumentException> {
        planStorageRules(request, success(StorageRulesPlan(indices)))
      }
    }
    assertEquals(
      listOf(1, 2),
      planStorageRules(request, success(StorageRulesPlan(listOf(1, 2)))).indices,
    )
  }

  @Test
  fun nativeFailuresWrongFramesAndSizeErrorsNeverRetry() {
    val request = StorageRulesRequest()
    for (envelope in
      listOf(
        ApiEnvelope(2, "storageRules", StorageRulesPlan(emptyList())),
        ApiEnvelope(1, "other", StorageRulesPlan(emptyList())),
      )) {
      assertFailsWith<IllegalArgumentException> {
        planStorageRules(request, respond(rustCbor.encodeToByteArray(envelope)))
      }
    }
    assertFailsWith<RustFailureException> {
      planStorageRules(
        request,
        respond(
          rustCbor.encodeToByteArray(
            ApiEnvelope<StorageRulesPlan>(
              1,
              "storageRules",
              error = RustError(RustErrorKind.ERROR, "fixture"),
            )
          )
        ),
      )
    }
    assertFailsWith<IllegalArgumentException> { planStorageRules(request) { _, _, _ -> 0 } }
    assertFailsWith<IllegalArgumentException> {
      planStorageRules(request) { _, _, out -> out.capacity() + 1 }
    }
    assertFailsWith<UnsatisfiedLinkError> {
      planStorageRules(request) { _, _, _ -> throw UnsatisfiedLinkError("fixture") }
    }
    var calls = 0
    assertFailsWith<IllegalStateException> {
      planStorageRules(request) { _, _, _ ->
        calls++
        error("fixture")
      }
    }
    assertEquals(1, calls)
  }

  private fun golden(name: String) =
    File("src/main/rust/crates/domain/test_data/storage_$name.cbor.hex")
      .readText()
      .trim()
      .chunked(2)
      .map { it.toInt(16).toByte() }
      .toByteArray()

  private fun success(plan: StorageRulesPlan) =
    respond(rustCbor.encodeToByteArray(ApiEnvelope(1, "storageRules", plan)))

  private fun respond(bytes: ByteArray): (ByteBuffer, Int, ByteBuffer) -> Int = { _, _, out ->
    out.put(bytes)
    bytes.size
  }
}
