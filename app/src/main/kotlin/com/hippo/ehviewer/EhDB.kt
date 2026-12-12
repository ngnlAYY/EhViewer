/*
 * Copyright 2016 Hippo Seven
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package com.hippo.ehviewer

import androidx.paging.PagingSource
import com.ehviewer.core.data.model.asEntity
import com.ehviewer.core.database.model.DownloadArtist
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.database.model.DownloadLabel
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.GalleryEntity
import com.ehviewer.core.database.model.QuickSearch
import com.ehviewer.core.files.delete
import com.ehviewer.core.files.sendTo
import com.ehviewer.core.model.GalleryInfo
import com.hippo.ehviewer.bridge.DatabaseSearchQueryRequest
import com.hippo.ehviewer.bridge.download.projectDownloadStartupStates
import com.hippo.ehviewer.bridge.resolveDatabaseSearchQuery
import com.hippo.ehviewer.bridge.storage.ArtistWire
import com.hippo.ehviewer.bridge.storage.DirnameWire
import com.hippo.ehviewer.bridge.storage.DownloadInfoWire
import com.hippo.ehviewer.bridge.storage.EhDatabaseBridge
import com.hippo.ehviewer.bridge.storage.EhDbOp
import com.hippo.ehviewer.bridge.storage.FilterWire
import com.hippo.ehviewer.bridge.storage.GalleryList
import com.hippo.ehviewer.bridge.storage.GalleryPagingSource
import com.hippo.ehviewer.bridge.storage.GalleryWire
import com.hippo.ehviewer.bridge.storage.GidArtists
import com.hippo.ehviewer.bridge.storage.GidPage
import com.hippo.ehviewer.bridge.storage.GidSlot
import com.hippo.ehviewer.bridge.storage.GroupCountWire
import com.hippo.ehviewer.bridge.storage.ImportArgs
import com.hippo.ehviewer.bridge.storage.ImportedWire
import com.hippo.ehviewer.bridge.storage.KeywordLimit
import com.hippo.ehviewer.bridge.storage.LabelWire
import com.hippo.ehviewer.bridge.storage.Observed
import com.hippo.ehviewer.bridge.storage.QuickSearchWire
import com.hippo.ehviewer.bridge.storage.ehDatabase
import com.hippo.ehviewer.bridge.storage.toEntity
import com.hippo.ehviewer.bridge.storage.toFilter
import com.hippo.ehviewer.bridge.storage.toInfo
import com.hippo.ehviewer.bridge.storage.toLabel
import com.hippo.ehviewer.bridge.storage.toQuickSearch
import com.hippo.ehviewer.bridge.storage.toWire
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.util.AppConfig
import kotlinx.coroutines.flow.Flow
import okio.Path
import splitties.init.appCtx

/**
 * `eh.db`: every query, write, migration, import and export runs in Rust (`EhDatabaseBridge`); Room
 * never opens the file. Each function keeps the meaning it had over Room's DAOs.
 */
object EhDB {
  private const val IMPORT_SCRATCH_NAME = "tmp.db"

  suspend fun putGalleryInfo(galleryInfo: GalleryEntity) =
    update(EhDbOp.PUT_GALLERY, galleryInfo.toWire())

  suspend fun updateGalleryInfo(galleryInfoList: List<GalleryEntity>) =
    update(EhDbOp.UPDATE_GALLERIES, galleryInfoList.map(GalleryEntity::toWire))

  fun getReadProgressFlow(gid: Long): Flow<Int> =
    EhDatabaseBridge.observe(Observed.PROGRESS_PAGE) { now<Long, Int>(EhDbOp.PROGRESS_PAGE, gid) }

  suspend fun getReadProgress(gid: Long): Int = query(EhDbOp.PROGRESS_PAGE, gid)

  suspend fun putReadProgress(gid: Long, page: Int) =
    update(EhDbOp.PUT_PROGRESS, GidPage(gid, page))

  suspend fun clearProgressInfo() = update(EhDbOp.CLEAR_PROGRESS)

  suspend fun getAllDownloadInfo() =
    projectDownloadStartupStates(
      query<List<DownloadInfoWire>>(EhDbOp.DOWNLOAD_INFOS).map(DownloadInfoWire::toInfo)
    )

  suspend fun updateDownloadInfo(downloadInfo: Collection<DownloadInfo>) =
    update(EhDbOp.UPDATE_DOWNLOADS, downloadInfo.map { it.downloadInfo.toWire() })

  suspend fun putDownloadInfo(downloadInfo: DownloadInfo) =
    update(EhDbOp.PUT_DOWNLOAD_INFO, downloadInfo.toWire())

  suspend fun removeDownloadInfo(downloadInfo: DownloadInfo) =
    removeDownloadInfo(listOf(downloadInfo))

  suspend fun randomLocalFav(): GalleryEntity? =
    query<GalleryWire?>(EhDbOp.RANDOM_LOCAL_FAVORITE)?.toEntity()

  suspend fun removeDownloadInfo(downloadInfo: List<DownloadInfo>) =
    update(EhDbOp.REMOVE_DOWNLOAD_INFOS, downloadInfo.map(DownloadInfo::toWire))

  suspend fun getDownloadDirname(gid: Long): String? = query(EhDbOp.DIRNAME, gid)

  suspend fun putDownloadDirname(gid: Long, dirname: String) =
    update(EhDbOp.PUT_DIRNAME, DirnameWire(gid, dirname))

  suspend fun removeDownloadDirname(gid: Long) = update(EhDbOp.REMOVE_DIRNAME, gid)

  val downloadsCountByLabel: Flow<Map<String?, Int>>
    get() = EhDatabaseBridge.observe(Observed.DOWNLOADS_BY_LABEL) { groups(EhDbOp.COUNT_BY_LABEL) }

  val downloadsCountByArtist: Flow<Map<String?, Int>>
    get() =
      EhDatabaseBridge.observe(Observed.DOWNLOADS_BY_ARTIST) { groups(EhDbOp.COUNT_BY_ARTIST) }

  suspend fun getAllDownloadLabelList(): List<DownloadLabel> =
    query<List<LabelWire>>(EhDbOp.LABELS).map(LabelWire::toLabel)

  suspend fun addDownloadLabel(raw: DownloadLabel): DownloadLabel {
    // Reset id
    raw.id = null
    raw.id = query<LabelWire, LabelWire>(EhDbOp.ADD_LABEL, raw.toWire()).id
    return raw
  }

  suspend fun updateDownloadLabel(raw: DownloadLabel) = updateDownloadLabel(listOf(raw))

  suspend fun updateDownloadLabel(downloadLabels: List<DownloadLabel>) =
    update(EhDbOp.UPDATE_LABELS, downloadLabels.map(DownloadLabel::toWire))

  suspend fun removeDownloadLabel(raw: DownloadLabel) = update(EhDbOp.REMOVE_LABEL, raw.toWire())

  suspend fun searchDownloadLabel(keyword: String, limit: Int): List<String> =
    query(EhDbOp.SEARCH_LABELS, KeywordLimit(keyword, limit))

  suspend fun putDownloadArtist(gid: Long, artists: List<DownloadArtist>) =
    update(EhDbOp.PUT_ARTISTS, GidArtists(gid, artists.map { ArtistWire(it.gid, it.artist) }))

  suspend fun removeLocalFavorites(galleryInfo: GalleryInfo) =
    removeLocalFavorites(listOf(galleryInfo))

  suspend fun removeLocalFavorites(galleryInfoList: Collection<GalleryInfo>) =
    update(EhDbOp.REMOVE_LOCAL_FAVORITES, galleryInfoList.map(GalleryInfo::gid))

  suspend fun containLocalFavorites(gid: Long): Boolean = query(EhDbOp.CONTAINS_LOCAL_FAVORITE, gid)

  suspend fun putLocalFavorites(galleryInfo: GalleryInfo) = putLocalFavorites(listOf(galleryInfo))

  suspend fun putLocalFavorites(galleryInfoList: Collection<GalleryInfo>) =
    update(EhDbOp.PUT_LOCAL_FAVORITES, galleryInfoList.map { it.asEntity().toWire() })

  suspend fun getAllQuickSearch(): List<QuickSearch> =
    query<List<QuickSearchWire>>(EhDbOp.QUICK_SEARCHES).map(QuickSearchWire::toQuickSearch)

  suspend fun insertQuickSearch(quickSearch: QuickSearch) {
    quickSearch.id = query<QuickSearchWire, Long>(EhDbOp.INSERT_QUICK_SEARCH, quickSearch.toWire())
  }

  suspend fun deleteQuickSearch(quickSearch: QuickSearch) =
    update(EhDbOp.REMOVE_QUICK_SEARCH, quickSearch.toWire())

  suspend fun updateQuickSearch(quickSearchList: List<QuickSearch>) =
    update(EhDbOp.UPDATE_QUICK_SEARCHES, quickSearchList.map(QuickSearch::toWire))

  val historyLazyList: PagingSource<Int, GalleryEntity>
    get() = GalleryPagingSource(GalleryList.HISTORY, null)

  fun searchHistory(keyword: String): PagingSource<Int, GalleryEntity> =
    GalleryPagingSource(
      GalleryList.HISTORY,
      resolveDatabaseSearchQuery(DatabaseSearchQueryRequest.create(keyword)),
    )

  val localFavLazyList: PagingSource<Int, GalleryEntity>
    get() = GalleryPagingSource(GalleryList.LOCAL_FAVORITES, null)

  val localFavCount: Flow<Int>
    get() =
      EhDatabaseBridge.observe(Observed.LOCAL_FAVORITE_COUNT) {
        now<Int>(EhDbOp.LOCAL_FAVORITE_COUNT)
      }

  fun searchLocalFav(keyword: String): PagingSource<Int, GalleryEntity> =
    GalleryPagingSource(
      GalleryList.LOCAL_FAVORITES,
      resolveDatabaseSearchQuery(DatabaseSearchQueryRequest.create(keyword)),
    )

  suspend fun putHistoryInfo(galleryInfo: GalleryInfo) =
    update(EhDbOp.PUT_HISTORY, galleryInfo.asEntity().toWire())

  suspend fun updateFavoriteSlot(gid: Long, slot: Int) =
    update(EhDbOp.UPDATE_FAVORITE_SLOT, GidSlot(gid, slot))

  suspend fun deleteHistoryInfo(galleryInfo: GalleryEntity) =
    update(EhDbOp.DELETE_HISTORY, galleryInfo.gid)

  suspend fun clearHistoryInfo() = update(EhDbOp.CLEAR_HISTORY)

  suspend fun getAllFilter(): List<Filter> =
    query<List<FilterWire>>(EhDbOp.FILTERS).map(FilterWire::toFilter)

  suspend fun addFilter(filter: Filter): Boolean {
    val added: FilterWire? = query(EhDbOp.ADD_FILTER, filter.toWire())
    return if (added != null) {
      filter.id = added.id
      true
    } else {
      false
    }
  }

  suspend fun deleteFilter(filter: Filter) = update(EhDbOp.DELETE_FILTER, filter.toWire())

  suspend fun updateFilter(filter: Filter) = update(EhDbOp.UPDATE_FILTER, filter.toWire())

  /** Rust checkpoints, vacuums and copies `eh.db` to a private file, which goes to [file]. */
  suspend fun exportDB(file: Path) {
    val copy = AppConfig.tempDir / "export.db"
    try {
      query<String, Long>(EhDbOp.EXPORT, copy.toString())
      copy sendTo file
    } finally {
      copy.delete()
    }
  }

  /**
   * [file] is copied to a private file Rust reads; Rust merges it through `tmp.db` like Room did.
   * What it added joins `DownloadManager`'s lists, also when a later step failed.
   */
  suspend fun importDB(file: Path) {
    val copy = AppConfig.tempDir / "import.db"
    try {
      file sendTo copy
      val scratch = appCtx.getDatabasePath(IMPORT_SCRATCH_NAME).path
      val imported: ImportedWire = query(EhDbOp.IMPORT, ImportArgs(copy.toString(), scratch))
      DownloadManager.adoptImported(
        imported.labels.map(LabelWire::toLabel),
        imported.downloads.map(DownloadInfoWire::toInfo),
      )
      imported.error?.let { throw IllegalStateException("Import failed: $it") }
    } finally {
      copy.delete()
    }
  }

  private fun groups(op: EhDbOp): Map<String?, Int> =
    now<List<GroupCountWire>>(op).associate { it.key to it.count }

  private inline fun <reified R> now(op: EhDbOp): R = EhDatabaseBridge.run { decode(exec(op)) }

  private inline fun <reified A, reified R> now(op: EhDbOp, args: A): R = EhDatabaseBridge.run {
    decode(exec(op, encode(args)))
  }

  private suspend inline fun <reified R> query(op: EhDbOp): R = ehDatabase { decode(exec(op)) }

  private suspend inline fun <reified A, reified R> query(op: EhDbOp, args: A): R = ehDatabase {
    decode(exec(op, encode(args)))
  }

  private suspend fun update(op: EhDbOp) {
    ehDatabase { exec(op) }
  }

  private suspend inline fun <reified A> update(op: EhDbOp, args: A) {
    ehDatabase { exec(op, encode(args)) }
  }
}
