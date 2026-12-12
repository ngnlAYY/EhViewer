package com.hippo.ehviewer.bridge.storage

import androidx.paging.PagingSource
import androidx.paging.PagingState
import com.ehviewer.core.database.model.GalleryEntity
import java.util.concurrent.CancellationException
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.launch

/** The lazy gallery lists of `HistoryDao` and `LocalFavoritesDao`. */
internal enum class GalleryList(val code: Int, val pages: Observed, val titlePages: Observed) {
  HISTORY(0, Observed.HISTORY_PAGES, Observed.HISTORY_TITLE_PAGES),
  LOCAL_FAVORITES(1, Observed.LOCAL_FAVORITE_PAGES, Observed.LOCAL_FAVORITE_TITLE_PAGES),
}

/**
 * room-paging 2.8.4's `LimitOffsetPagingSource` (`CommonLimitOffsetImpl`) over `ehviewer-storage`'s
 * paging port. [title] is the whole `GALLERIES_FTS MATCH` argument.
 *
 * Like Room it watches its tables from construction and invalidates itself on a change once the
 * first load completed; later loads reuse the first load's count and answer `Invalid` when a change
 * arrived meanwhile; every failure is `LoadResult.Error`.
 */
internal class GalleryPagingSource(private val list: GalleryList, private val title: String?) :
  PagingSource<Int, GalleryEntity>() {
  private val itemCount = AtomicInteger(INITIAL_ITEM_COUNT)
  private val refreshComplete = AtomicBoolean(false)

  init {
    val observed = if (title == null) list.pages else list.titlePages
    val job =
      EhDatabaseBridge.scope.launch {
        EhDatabaseBridge.changes(observed, emitInitialState = false).collect {
          if (invalid) throw CancellationException("PagingSource is invalid")
          if (refreshComplete.get()) invalidate()
        }
      }
    registerInvalidatedCallback { job.cancel() }
  }

  override val jumpingSupported: Boolean
    get() = true

  override suspend fun load(params: LoadParams<Int>): LoadResult<Int, GalleryEntity> {
    val count = itemCount.get()
    return try {
      if (count == INITIAL_ITEM_COUNT) {
        initialLoad(params).also { refreshComplete.compareAndSet(false, true) }
      } else {
        nonInitialLoad(params, count)
      }
    } catch (e: Exception) {
      LoadResult.Error(e)
    }
  }

  private suspend fun initialLoad(params: LoadParams<Int>): LoadResult<Int, GalleryEntity> {
    val first: InitialPageWire? = ehDatabase {
      decode(exec(EhDbOp.INITIAL_LOAD, encode(args(params, null))))
    }
    // Only a negative refresh key, which Paging never sends, gets here; Room would also have kept
    // the count.
    first ?: throw negativeItemsBefore()
    itemCount.set(first.itemCount)
    return first.page.toResult()
  }

  private suspend fun nonInitialLoad(
    params: LoadParams<Int>,
    count: Int,
  ): LoadResult<Int, GalleryEntity> {
    val result = ehDatabase {
      val page: PageWire? = decode(exec(EhDbOp.LOAD, encode(args(params, count))))
      val result = page?.toResult() ?: throw negativeItemsBefore()
      // `InvalidationTracker.refresh(tables)`, which invalidates this source on a change.
      dispatchChanges()
      result
    }
    return if (invalid) LoadResult.Invalid() else result
  }

  override fun getRefreshKey(state: PagingState<Int, GalleryEntity>): Int? = EhDatabaseBridge.run {
    decode(
      exec(
        EhDbOp.REFRESH_KEY,
        encode(RefreshKeyArgs(state.anchorPosition, state.config.initialLoadSize)),
      )
    )
  }

  private fun args(params: LoadParams<Int>, count: Int?) =
    LoadArgs(
      list = list.code,
      title = title,
      kind =
        when (params) {
          is LoadParams.Refresh -> 0
          is LoadParams.Prepend -> 1
          is LoadParams.Append -> 2
        },
      key = params.key,
      loadSize = params.loadSize,
      itemCount = count,
    )

  private companion object {
    const val INITIAL_ITEM_COUNT = -1

    /** What `LoadResult.Page` throws for a page starting before the first item. */
    fun negativeItemsBefore() = IllegalArgumentException("itemsBefore cannot be negative")

    fun PageWire.toResult(): LoadResult<Int, GalleryEntity> =
      LoadResult.Page(data.map { it.toEntity() }, prevKey, nextKey, itemsBefore, itemsAfter)
  }
}
