package com.hippo.ehviewer.download

import com.ehviewer.core.database.model.DownloadInfo
import com.hippo.ehviewer.bridge.decodeDownloadSort
import com.hippo.ehviewer.bridge.encodeDownloadSort
import com.hippo.ehviewer.client.EhUtils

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

  fun comparator(): Comparator<DownloadInfo> {
    var comparator =
      when (field) {
        Field.GID -> compareBy { it.gid }
        Field.TITLE -> compareBy { EhUtils.getSuitableTitle(it) }
        Field.TIME -> compareBy { it.time }
        Field.PAGES -> compareBy<DownloadInfo> { it.pages }
      }
    if (order == Order.DESC) {
      comparator = comparator.reversed()
    }
    if (field == Field.PAGES) {
      comparator = comparator.thenByDescending { it.time }
    }
    if (groupByDownloadLabel) {
      comparator = compareBy<DownloadInfo> { it.label }.then(comparator)
    }
    return comparator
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
