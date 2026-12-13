package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.decodeHex
import java.io.File
import java.nio.ByteBuffer

/**
 * `crates/net/test_data/http_defaults_wire.tsv`: the requests the Kotlin tests send, by name, with
 * the Rust envelope for each. The Rust tests check every line against `eh_net::http_defaults`.
 */
internal object HttpDefaultsWire {
  private class Case(val name: String, val request: String, val response: String)

  private val cases =
    File("src/main/rust/crates/net/test_data/http_defaults_wire.tsv")
      .readLines()
      .filter { it.isNotEmpty() }
      .map { line -> line.split('\t').let { Case(it[0], it[1], it[2]) } }

  val names: List<String>
    get() = cases.map { it.name }

  fun request(name: String): String = cases.single { it.name == name }.request

  private fun ByteArray.hex() =
    joinToString(separator = "") { it.toUByte().toString(16).padStart(2, '0') }

  /** Rust's envelope for exactly these request bytes; a request the table lacks fails. */
  fun nativeCall(buffer: ByteBuffer, size: Int): ByteArray {
    val hex = ByteArray(size).also { buffer.get(it) }.hex()
    val case = checkNotNull(cases.firstOrNull { it.request == hex }) { "No Rust answer for $hex" }
    return case.response.decodeHex()
  }

  val plan: (HttpDefaultsRequest) -> HttpDefaultsPlan = { planHttpDefaults(it, ::nativeCall) }
}
