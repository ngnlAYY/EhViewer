package com.hippo.ehviewer.bridge

import java.io.File
import java.nio.ByteBuffer

/**
 * A `crates/<crate>/test_data/<name>.tsv` table: the requests the Kotlin tests send, by name, with
 * the Rust envelope for each. The Rust tests rebuild every line from the Rust code.
 */
internal class WireTable(name: String, crate: String = "net") {
  private class Case(val name: String, val request: String, val response: String)

  private val cases =
    File("src/main/rust/crates/$crate/test_data/$name.tsv")
      .readLines()
      .filter { it.isNotEmpty() }
      .map { line -> line.split('\t').let { Case(it[0], it[1], it[2]) } }

  val names: List<String>
    get() = cases.map { it.name }

  fun request(name: String): String = cases.single { it.name == name }.request

  /** Rust's envelope for exactly these request bytes; a request the table lacks fails. */
  fun nativeCall(buffer: ByteBuffer, size: Int): ByteArray {
    val hex = ByteArray(size).also { buffer.get(it) }.hex()
    val case = checkNotNull(cases.firstOrNull { it.request == hex }) { "No Rust answer for $hex" }
    return case.response.decodeHex()
  }

  /** [nativeCall] for the bridges that write their answer into a direct response buffer. */
  fun bufferCall(request: ByteBuffer, size: Int, response: ByteBuffer): Int {
    val bytes = nativeCall(request, size)
    response.put(bytes)
    return bytes.size
  }

  companion object {
    fun ByteArray.hex() =
      joinToString(separator = "") { it.toUByte().toString(16).padStart(2, '0') }
  }
}
