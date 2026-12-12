package com.hippo.ehviewer.bridge.storage

import com.hippo.ehviewer.bridge.rustCbor
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray
import splitties.init.appCtx

/** Op codes of eh_ffi's `jvm/eh_database`; [writes] ops are followed by change dispatch. */
internal enum class EhDbOp(val code: Int, val writes: Boolean = false) {
  PUT_GALLERY(101, writes = true),
  UPDATE_GALLERIES(102, writes = true),
  PROGRESS_PAGE(103),
  PUT_PROGRESS(104, writes = true),
  CLEAR_PROGRESS(105, writes = true),
  RANDOM_LOCAL_FAVORITE(106),
  REMOVE_LOCAL_FAVORITES(107, writes = true),
  CONTAINS_LOCAL_FAVORITE(108),
  PUT_LOCAL_FAVORITES(109, writes = true),
  LOCAL_FAVORITE_COUNT(110),
  PUT_HISTORY(111, writes = true),
  UPDATE_FAVORITE_SLOT(112, writes = true),
  DELETE_HISTORY(113, writes = true),
  CLEAR_HISTORY(114, writes = true),
  DOWNLOAD_INFOS(201),
  UPDATE_DOWNLOADS(202, writes = true),
  PUT_DOWNLOAD_INFO(203, writes = true),
  REMOVE_DOWNLOAD_INFOS(204, writes = true),
  DIRNAME(205),
  PUT_DIRNAME(206, writes = true),
  REMOVE_DIRNAME(207, writes = true),
  COUNT_BY_LABEL(208),
  COUNT_BY_ARTIST(209),
  PUT_ARTISTS(210, writes = true),
  LABELS(301),
  ADD_LABEL(302, writes = true),
  UPDATE_LABELS(303, writes = true),
  REMOVE_LABEL(304, writes = true),
  SEARCH_LABELS(305),
  QUICK_SEARCHES(306),
  INSERT_QUICK_SEARCH(307, writes = true),
  REMOVE_QUICK_SEARCH(308, writes = true),
  UPDATE_QUICK_SEARCHES(309, writes = true),
  FILTERS(310),
  ADD_FILTER(311, writes = true),
  DELETE_FILTER(312, writes = true),
  UPDATE_FILTER(313, writes = true),
  INITIAL_LOAD(401),
  LOAD(402),
  REFRESH_KEY(403),
  SUBSCRIBE(501),
  UNSUBSCRIBE(502),
  TAKE_CHANGES(503),
  EXPORT(601),
  IMPORT(602, writes = true),
}

/**
 * The table sets Room's generated code observes, by `ordinal` (`invalidation::observed` in Rust).
 */
internal enum class Observed {
  /** `ProgressDao.getPageFlow`. */
  PROGRESS_PAGE,
  /** `DownloadsDao.countByLabel`. */
  DOWNLOADS_BY_LABEL,
  /** `DownloadsDao.countByArtist`. */
  DOWNLOADS_BY_ARTIST,
  /** `LocalFavoritesDao.count`. */
  LOCAL_FAVORITE_COUNT,
  /** `HistoryDao.joinListLazy()`. */
  HISTORY_PAGES,
  /** `HistoryDao.joinListLazy(title)`. */
  HISTORY_TITLE_PAGES,
  /** `LocalFavoritesDao.joinListLazy()`. */
  LOCAL_FAVORITE_PAGES,
  /** `LocalFavoritesDao.joinListLazy(title)`. */
  LOCAL_FAVORITE_TITLE_PAGES,
}

/**
 * `eh.db`, owned by `ehviewer-storage` through `eh_ffi`; Room never opens it (ADR 0009 §7). Rust
 * runs every query, write, migration, import and export. Kotlin sends one op at a time and, after
 * each write, hands the changed observed sets to their Flows and paging sources like Room's
 * `InvalidationTracker`.
 */
internal object EhDatabaseBridge {
  private const val DATABASE_NAME = "eh.db"
  private val EMPTY = ByteArray(0)

  private val opened by lazy {
    nativeOpenEhDatabaseV1(
      appCtx.getDatabasePath(DATABASE_NAME).path,
      DevicePlatform.lowRam,
      DevicePlatform.pageSize,
      DevicePlatform.locale,
    )
  }

  private val observers = ConcurrentHashMap<Long, () -> Unit>()

  /** Room's `RoomDatabase.getCoroutineScope()`: where paging sources watch for changes. */
  val scope = CoroutineScope(Dispatchers.IO + SupervisorJob())

  /** Runs [op] on the calling thread, then dispatches the changes a write made. */
  fun exec(op: EhDbOp, args: ByteArray = EMPTY): ByteArray {
    opened
    val result = nativeEhDatabaseCallV1(op.code, args)
    if (op.writes) dispatchChanges()
    return result
  }

  inline fun <reified A> encode(args: A): ByteArray = rustCbor.encodeToByteArray(args)

  inline fun <reified R> decode(bytes: ByteArray): R = rustCbor.decodeFromByteArray(bytes)

  /** `InvalidationTracker.refresh`: hands each changed subscription its notification. */
  fun dispatchChanges() {
    val changed: List<Long> = decode(exec(EhDbOp.TAKE_CHANGES))
    changed.forEach { observers[it]?.invoke() }
  }

  private fun subscribe(observed: Observed, onChange: () -> Unit): Long {
    val id: Long = decode(exec(EhDbOp.SUBSCRIBE, encode(observed.ordinal)))
    observers[id] = onChange
    return id
  }

  private fun unsubscribe(id: Long) {
    observers.remove(id)
    exec(EhDbOp.UNSUBSCRIBE, encode(id))
  }

  /**
   * `InvalidationTracker.createFlow`: one signal per change of [observed] (conflated), and first
   * one for the current state when [emitInitialState].
   */
  fun changes(observed: Observed, emitInitialState: Boolean): Flow<Unit> = callbackFlow {
    val id = subscribe(observed) { trySend(Unit) }
    if (emitInitialState) trySend(Unit)
    awaitClose { unsubscribe(id) }
  }
    .buffer(Channel.CONFLATED)
    .flowOn(Dispatchers.IO)

  /** A Room DAO `Flow`: [query] now and again after every change of [observed]. */
  fun <T> observe(observed: Observed, query: () -> T): Flow<T> =
    changes(observed, emitInitialState = true).map { withContext(Dispatchers.IO) { query() } }
}

/** Runs [block] off the main thread, like Room's suspend DAO methods. */
internal suspend inline fun <T> ehDatabase(crossinline block: EhDatabaseBridge.() -> T): T =
  withContext(Dispatchers.IO) { EhDatabaseBridge.block() }

private external fun nativeOpenEhDatabaseV1(
  path: String,
  lowRam: Boolean,
  pageSize: Long,
  locale: String,
)

private external fun nativeEhDatabaseCallV1(op: Int, args: ByteArray): ByteArray
