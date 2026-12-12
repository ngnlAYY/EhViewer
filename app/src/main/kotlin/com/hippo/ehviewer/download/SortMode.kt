package com.hippo.ehviewer.download

import com.hippo.ehviewer.bridge.decodeDownloadSort
import com.hippo.ehviewer.bridge.encodeDownloadSort

data class SortMode(val field: Field, val order: Order, val groupByDownloadLabel: Boolean = false) {
  val flag
    get() = encodeDownloadSort(field.value, order.value, groupByDownloadLabel)

  enum class Field(val value: Int) {
    GID(0),
    TITLE(1),
    TIME(2),
    PAGES(4),
  }

  enum class Order(val value: Int) {
    ASC(0),
    DESC(1),
  }

  companion object {
    fun from(flag: Int): SortMode {
      val decoded = decodeDownloadSort(flag)
      return SortMode(
        Field.entries.first { it.value == decoded.field },
        Order.entries.first { it.value == decoded.order },
        decoded.group,
      )
    }

    /**
     * Persisted flag of [Default] (time, descending, ungrouped). Settings reads it during
     * initialization, possibly before the native library loads; tests pin it to the Rust codec.
     */
    const val DEFAULT_FLAG = 5
    val Default = SortMode(Field.TIME, Order.DESC)
    val All =
      listOf(
        Default,
        SortMode(Field.TIME, Order.ASC),
        SortMode(Field.GID, Order.DESC),
        SortMode(Field.GID, Order.ASC),
        SortMode(Field.TITLE, Order.ASC),
        SortMode(Field.TITLE, Order.DESC),
        SortMode(Field.PAGES, Order.ASC),
        SortMode(Field.PAGES, Order.DESC),
      )
  }
}
