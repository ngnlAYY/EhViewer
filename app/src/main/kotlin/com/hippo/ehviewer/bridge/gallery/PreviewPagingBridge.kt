package com.hippo.ehviewer.bridge.gallery

private const val MAX_FACTS = 1024 * 1024

/** Integer preview window. Android keeps Paging objects, the preview map and HTTP. */
internal data class PreviewWindow(
  val start: Int,
  val end: Int,
  val previous: Int?,
  val next: Int?,
  val itemsBefore: Int,
  val itemsAfter: Int,
)

internal enum class PreviewLoad(val code: Int) {
  REFRESH(0),
  PREPEND(1),
  APPEND(2),
}

/** Clipped refresh key; null without an anchor. */
internal fun previewRefreshKey(
  anchor: Int?,
  initialLoadSize: Int,
  nativeCall: (Int, IntArray) -> IntArray = ::nativePreviewPagingV1,
): Int? {
  val result = nativeCall(0, intArrayOf(if (anchor == null) 0 else 1, anchor ?: 0, initialLoadSize))
  require(
    result.size == 2 && result[0] in 0..1 && result[1] >= 0 && (result[0] == 1 || result[1] == 0)
  ) {
    "Invalid preview refresh key"
  }
  return result[1].takeIf { result[0] == 1 }
}

/** One load window with Java Int arithmetic, keys and placeholder counts. */
internal fun previewWindow(
  load: PreviewLoad,
  key: Int,
  loadSize: Int,
  itemCount: Int,
  nativeCall: (Int, IntArray) -> IntArray = ::nativePreviewPagingV1,
): PreviewWindow {
  val result = nativeCall(1, intArrayOf(load.code, key, loadSize, itemCount))
  require(
    result.size == 8 &&
      result[2] in 0..1 &&
      result[4] in 0..1 &&
      (result[2] == 1 || result[3] == 0) &&
      (result[4] == 1 || result[5] == 0)
  ) {
    "Invalid preview window"
  }
  return PreviewWindow(
    start = result[0],
    end = result[1],
    previous = result[3].takeIf { result[2] == 1 },
    next = result[5].takeIf { result[4] == 1 },
    itemsBefore = result[6],
    itemsAfter = result[7],
  )
}

/**
 * Distinct uncached preview pages in first-seen order. A zero page size with an uncached position
 * throws [ArithmeticException], as the original integer division did.
 */
internal fun missingPreviewPages(
  pageSize: Int,
  window: PreviewWindow,
  nativeCall: (Int, IntArray) -> IntArray = ::nativePreviewPagingV1,
  cached: (Int) -> Boolean,
): List<Int> {
  val count = if (window.start > window.end) 0L else window.end.toLong() - window.start + 1
  require(count <= MAX_FACTS - 3) { "Preview window exceeds limit" }
  val facts = IntArray(3 + count.toInt())
  facts[0] = pageSize
  facts[1] = window.start
  facts[2] = window.end
  for (offset in 0 until count.toInt()) {
    facts[3 + offset] = if (cached(window.start + offset)) 1 else 0
  }
  val pages = nativeCall(2, facts)
  require(pages.size <= count && pages.toSet().size == pages.size) { "Invalid preview pages" }
  return pages.asList()
}

private external fun nativePreviewPagingV1(operation: Int, facts: IntArray): IntArray
