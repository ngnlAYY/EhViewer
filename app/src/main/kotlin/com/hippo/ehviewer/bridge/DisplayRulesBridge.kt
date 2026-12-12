package com.hippo.ehviewer.bridge

import com.hippo.ehviewer.client.parser.Archive

private const val MAX_FACTS = 1024 * 1024
private val SORT_FIELDS = setOf(0, 1, 2, 4)

private fun Boolean.fact() = if (this) 1 else 0

/** Rating text bucket 1..10, or 0 for the none text. NaN throws like Kotlin `roundToInt`. */
internal fun ratingBucket(
  rating: Float,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeDisplayRulesV1,
): Int {
  val result = nativeCall(0, intArrayOf(rating.toRawBits()))
  require(result.size == 1 && result[0] in 0..10) { "Invalid rating bucket" }
  return result[0]
}

/** Minimum selectable rating; values at or above one half keep their exact bits. */
internal fun ratingAtLeastHalf(
  rating: Float,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeDisplayRulesV1,
): Float {
  val result = nativeCall(1, intArrayOf(rating.toRawBits()))
  require(result.size == 1) { "Invalid rating" }
  return Float.fromBits(result[0])
}

internal enum class ArchiveName {
  ORIGINAL,
  RESAMPLE,
  SERVER,
}

internal class ArchiveDisplay(val archive: Archive, val name: ArchiveName, val freeCost: Boolean)

/** Regular options followed by H@H options, each in source order. */
internal class ArchiveDisplayPlan(val regular: List<ArchiveDisplay>, val hath: List<ArchiveDisplay>)

internal fun archiveDisplayPlan(
  items: List<Archive>,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeDisplayRulesV1,
): ArchiveDisplayPlan {
  val facts = buildList {
    add(items.size)
    items.forEach { archive ->
      add(archive.isHath.fact())
      for (text in listOf(archive.res, archive.cost)) {
        add(text.length)
        text.forEach { add(it.code) }
      }
    }
  }
    .toIntArray()
  require(facts.size <= MAX_FACTS) { "Archive list exceeds limit" }
  val result = nativeCall(2, facts)
  require(result.size == 1 + items.size * 3 && result[0] in 0..items.size) {
    "Invalid archive plan"
  }
  val displays =
    items.indices.map { position ->
      val source = result[1 + position * 3]
      val name = result[2 + position * 3]
      val cost = result[3 + position * 3]
      require(source in items.indices && name in ArchiveName.entries.indices && cost in 0..1) {
        "Invalid archive option"
      }
      source to ArchiveDisplay(items[source], ArchiveName.entries[name], cost == 0)
    }
  require(displays.map { it.first }.toSet().size == items.size) { "Duplicate archive option" }
  require(
    displays.withIndex().all { (index, display) ->
      items[display.first].isHath == (index >= result[0])
    }
  ) {
    "Invalid archive grouping"
  }
  val plan = displays.map { it.second }
  return ArchiveDisplayPlan(plan.take(result[0]), plan.drop(result[0]))
}

internal data class DownloadSortFlag(val field: Int, val order: Int, val group: Boolean)

/** Persisted download sort flag from field/order codes and label grouping. */
internal fun encodeDownloadSort(
  field: Int,
  order: Int,
  group: Boolean,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeDisplayRulesV1,
): Int {
  val result = nativeCall(3, intArrayOf(field, order, group.fact()))
  require(result.size == 1) { "Invalid download sort flag" }
  return result[0]
}

/** Decoded download sort flag; unknown field codes fall back to time. */
internal fun decodeDownloadSort(
  flag: Int,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeDisplayRulesV1,
): DownloadSortFlag {
  val result = nativeCall(4, intArrayOf(flag))
  require(result.size == 3 && result[0] in SORT_FIELDS && result[1] in 0..1 && result[2] in 0..1) {
    "Invalid download sort mode"
  }
  return DownloadSortFlag(result[0], result[1], result[2] == 1)
}

private external fun nativeDisplayRulesV1(operation: Int, facts: IntArray): IntArray
