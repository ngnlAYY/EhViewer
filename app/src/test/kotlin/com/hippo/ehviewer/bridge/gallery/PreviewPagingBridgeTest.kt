package com.hippo.ehviewer.bridge.gallery

import androidx.paging.PagingConfig
import androidx.paging.PagingSource.LoadParams
import androidx.paging.PagingState
import com.hippo.ehviewer.bridge.updater.UpdaterHostLibrary
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class PreviewPagingBridgeTest {
  init {
    UpdaterHostLibrary.load()
  }

  // The removed PagingUtils/GalleryDetailContent arithmetic, kept verbatim as the oracle.
  private fun <Value : Any> PagingState<Int, Value>.oracleRefreshKey() =
    when (val anchorPosition = anchorPosition) {
      null -> null
      else -> maxOf(0, anchorPosition - (config.initialLoadSize / 2))
    }

  private fun oracleOffset(params: LoadParams<Int>, key: Int, itemCount: Int) =
    when (params) {
      is LoadParams.Prepend -> if (key < params.loadSize) 0 else key - params.loadSize
      is LoadParams.Append -> key
      is LoadParams.Refresh -> if (key >= itemCount) maxOf(0, itemCount - params.loadSize) else key
    }

  private fun oracleLimit(params: LoadParams<Int>, key: Int) =
    when (params) {
      is LoadParams.Prepend -> if (key < params.loadSize) key else params.loadSize
      else -> params.loadSize
    }

  @Test
  fun windowsMatchRemovedKotlinArithmetic() {
    val values = listOf(Int.MIN_VALUE, -3, -1, 0, 1, 2, 19, 20, 21, 45, 100, Int.MAX_VALUE)
    for (key in values) for (load in values.filter { it > 0 }) for (pages in values) {
      for ((params, kind) in
        listOf(
          LoadParams.Refresh(key, load, false) to PreviewLoad.REFRESH,
          LoadParams.Prepend(key, load, false) to PreviewLoad.PREPEND,
          LoadParams.Append(key, load, false) to PreviewLoad.APPEND,
        )) {
        val up = oracleOffset(params, key, pages)
        val end = (up + oracleLimit(params, key) - 1).coerceAtMost(pages - 1)
        val empty = up > end
        val expected =
          PreviewWindow(
            start = up,
            end = end,
            previous = if (up <= 0 || empty) null else up,
            next = if (end == pages - 1) null else end + 1,
            itemsBefore = up,
            itemsAfter = pages - end - 1,
          )
        assertEquals(expected, previewWindow(kind, key, load, pages), "$params $pages")
      }
    }
  }

  @Test
  fun refreshKeysMatchClippedAnchor() {
    for (anchor in listOf(null, Int.MIN_VALUE, -1, 0, 3, 10, 11, 30, Int.MAX_VALUE)) {
      for (initial in listOf(1, 2, 20, 21, 60, Int.MAX_VALUE)) {
        val state =
          PagingState<Int, Int>(
            emptyList(),
            anchor,
            PagingConfig(pageSize = 1, initialLoadSize = initial),
            0,
          )
        assertEquals(state.oracleRefreshKey(), previewRefreshKey(anchor, initial))
      }
    }
  }

  @Test
  fun missingPagesMatchFilterDivideAndDistinct() {
    val random = Random(3)
    repeat(300) {
      val pageSize = random.nextInt(1, 41)
      val pages = random.nextInt(0, 400)
      val cached = (0 until pages).filter { random.nextInt(3) == 0 }.toSet()
      val window =
        previewWindow(PreviewLoad.entries.random(random), random.nextInt(0, pages + 5), 40, pages)
      val expected =
        (window.start..window.end).filterNot { it in cached }.map { it / pageSize }.toSet().toList()
      assertEquals(expected, missingPreviewPages(pageSize, window) { it in cached })
    }
    val window = previewWindow(PreviewLoad.REFRESH, 0, 2, 2)
    assertFailsWith<ArithmeticException> { missingPreviewPages(0, window) { false } }
    assertEquals(emptyList(), missingPreviewPages(0, window) { true })
  }

  @Test
  fun invalidNativePlansNeverReachPaging() {
    for (result in listOf(intArrayOf(), intArrayOf(2, 0), intArrayOf(0, 3), intArrayOf(1, -1))) {
      assertFailsWith<IllegalArgumentException> { previewRefreshKey(1, 2) { _, _ -> result } }
    }
    for (result in
      listOf(
        intArrayOf(0),
        intArrayOf(0, 1, 2, 0, 0, 0, 0, 0),
        intArrayOf(0, 1, 0, 5, 0, 0, 0, 0),
      )) {
      assertFailsWith<IllegalArgumentException> {
        previewWindow(PreviewLoad.APPEND, 0, 1, 1) { _, _ -> result }
      }
    }
    val window = PreviewWindow(0, 1, null, null, 0, 0)
    for (result in listOf(intArrayOf(0, 1, 2), intArrayOf(0, 0))) {
      assertFailsWith<IllegalArgumentException> {
        missingPreviewPages(1, window, { _, _ -> result }) { false }
      }
    }
  }
}
