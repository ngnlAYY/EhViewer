package com.hippo.ehviewer.bridge.storage

import kotlin.test.Test
import kotlin.test.assertEquals

class SearchHistoryBridgeTest {
  @Test
  fun suggestionCborGoldensFromRustDecodeInOrder() {
    // eh_ffi search_history test: ["ΣΟ", "ab"] newest first, then an empty list.
    val golden = intArrayOf(0x82, 0x64, 0xce, 0xa3, 0xce, 0x9f, 0x62, 0x61, 0x62)
    assertEquals(listOf("ΣΟ", "ab"), decodeSuggestions(golden.toBytes()))
    assertEquals(emptyList(), decodeSuggestions(intArrayOf(0x80).toBytes()))
  }

  private fun IntArray.toBytes() = ByteArray(size) { this[it].toByte() }
}
