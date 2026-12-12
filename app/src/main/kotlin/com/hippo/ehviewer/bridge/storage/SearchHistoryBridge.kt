package com.hippo.ehviewer.bridge.storage

import android.app.ActivityManager
import android.os.StatFs
import androidx.core.content.getSystemService
import com.hippo.ehviewer.bridge.rustCbor
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromByteArray
import splitties.init.appCtx

/**
 * `search_database.db`, owned by `ehviewer-storage` through `eh_ffi`; Room never opens it (ADR 0009
 * §7). Rust runs every query, write, migration and validation. Kotlin only supplies what Android
 * reads from the device when it opens a database.
 */
object SearchHistory {
  private const val DATABASE_NAME = "search_database.db"

  private val opened by lazy {
    // Room's JournalMode.AUTOMATIC and SQLiteGlobal.getDefaultPageSize().
    val lowRam = appCtx.getSystemService<ActivityManager>()?.isLowRamDevice != false
    nativeOpenSearchDatabaseV1(
      appCtx.getDatabasePath(DATABASE_NAME).path,
      lowRam,
      StatFs("/data").blockSizeLong,
      Locale.getDefault().toString(),
    )
  }

  /** `SearchDao.suggestions`: recent queries for a blank prefix, else `LIKE prefix%`. */
  suspend fun suggestions(prefix: String, limit: Int): List<String> = io {
    decodeSuggestions(nativeSearchSuggestionsV1(prefix, limit))
  }

  /** `deleteQuery(query)`, then `insert(Search(now, query))`. */
  suspend fun record(query: String) = io { nativeRecordSearchV1(query, System.currentTimeMillis()) }

  /** `SearchDao.deleteQuery(query)`. */
  suspend fun delete(query: String) = io { nativeDeleteSearchQueryV1(query) }

  /** `SearchDao.clear()`. */
  suspend fun clear() = io { nativeClearSearchesV1() }

  private suspend inline fun <T> io(crossinline call: () -> T): T =
    withContext(Dispatchers.IO) {
      opened
      call()
    }
}

/** Decodes the CBOR array of queries `nativeSearchSuggestionsV1` returns. */
internal fun decodeSuggestions(bytes: ByteArray): List<String> = rustCbor.decodeFromByteArray(bytes)

private external fun nativeOpenSearchDatabaseV1(
  path: String,
  lowRam: Boolean,
  pageSize: Long,
  locale: String,
)

private external fun nativeSearchSuggestionsV1(prefix: String, limit: Int): ByteArray

private external fun nativeRecordSearchV1(query: String, date: Long)

private external fun nativeDeleteSearchQueryV1(query: String)

private external fun nativeClearSearchesV1()
