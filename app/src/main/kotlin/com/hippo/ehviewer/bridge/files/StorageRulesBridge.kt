@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.files

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

@Serializable
internal data class StorageRulesRequest(
  @EncodeDefault val version: Int = 1,
  @EncodeDefault val modified: List<Long> = emptyList(),
  @EncodeDefault val maxItems: Int = 0,
)

@Serializable internal data class StorageRulesPlan(val indices: List<Int>)

/** Raw UTF-16LE code units, including lone surrogates; not Charset replacement encoding. */
internal fun String.toUtf16LeBytes(): ByteArray =
  ByteArray(Math.multiplyExact(length, 2)).also {
    for (index in indices) {
      it[index * 2] = this[index].code.toByte()
      it[index * 2 + 1] = (this[index].code ushr 8).toByte()
    }
  }

/** Rust selects the stale files to delete, keeping the newest [StorageRulesRequest.maxItems]. */
internal fun planStorageRules(
  request: StorageRulesRequest,
  nativeCall: (ByteBuffer, Int, ByteBuffer) -> Int = ::nativePlanStorageRulesV1,
): StorageRulesPlan {
  require(request.version == 1 && request.modified.size <= 100_000) {
    "Invalid storage rule request"
  }
  val encoded = rustCbor.encodeToByteArray(request)
  require(encoded.size in 1..32 * 1024 * 1024) { "Invalid storage rule request size" }
  val capacity = Math.addExact(512, Math.multiplyExact(request.modified.size, 64))
  val input =
    ByteBuffer.allocateDirect(encoded.size).apply {
      put(encoded)
      flip()
    }
  val output = ByteBuffer.allocateDirect(capacity)
  val size = nativeCall(input, encoded.size, output)
  require(size in 1..capacity) { "Invalid storage rule response size" }
  val bytes =
    ByteArray(size).also {
      output.position(0)
      output.get(it)
    }
  val envelope = rustCbor.decodeFromByteArray<ApiEnvelope<StorageRulesPlan>>(bytes)
  require(envelope.version == 1 && envelope.module == "storageRules") {
    "Invalid storage rule envelope"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val plan = checkNotNull(envelope.payload) { "Missing storage rule payload" }
  val count = request.modified.size
  val expected = (count.toLong() - maxOf(request.maxItems, 0)).coerceAtLeast(0).toInt()
  require(
    plan.indices.distinct().size == plan.indices.size &&
      plan.indices.size == expected &&
      plan.indices.all { it in 0 until count }
  ) {
    "Invalid storage index plan"
  }
  return plan
}

private external fun nativePlanStorageRulesV1(
  request: ByteBuffer,
  size: Int,
  response: ByteBuffer,
): Int
