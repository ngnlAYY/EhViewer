package com.hippo.ehviewer.bridge.storage

import com.ehviewer.core.database.model.DownloadArtist
import com.ehviewer.core.database.model.DownloadEntity
import com.ehviewer.core.database.model.DownloadInfo
import com.ehviewer.core.database.model.DownloadLabel
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.database.model.GalleryEntity
import com.ehviewer.core.database.model.QuickSearch
import kotlinx.serialization.Serializable

// CBOR records of eh.db rows, field for field like eh_ffi's jvm/eh_database/wire.rs. No default
// values: Cbor skips properties equal to their default, and Rust expects every field.

@Serializable
internal data class GalleryWire(
  val gid: Long,
  val token: String,
  val title: String?,
  val titleJpn: String?,
  val thumbKey: String?,
  val category: Int,
  val posted: String?,
  val uploader: String?,
  val rating: Float,
  val simpleTags: List<String>?,
  val pages: Int,
  val simpleLanguage: String?,
  val favoriteSlot: Int,
)

@Serializable
internal data class DownloadWire(
  val gid: Long,
  val state: Int,
  val legacy: Int,
  val time: Long,
  val label: String?,
)

@Serializable
internal data class DownloadInfoWire(
  val gallery: GalleryWire,
  val dirname: String?,
  val artists: List<String>,
  val download: DownloadWire,
)

@Serializable internal data class ArtistWire(val gid: Long, val artist: String)

@Serializable internal data class DirnameWire(val gid: Long, val dirname: String)

@Serializable internal data class GroupCountWire(val key: String?, val count: Int)

@Serializable internal data class LabelWire(val label: String, val position: Int, val id: Long?)

@Serializable
internal data class QuickSearchWire(
  val id: Long?,
  val name: String,
  val mode: Int,
  val category: Int,
  val keyword: String?,
  val advanceSearch: Int,
  val minRating: Int,
  val pageFrom: Int,
  val pageTo: Int,
  val position: Int,
)

@Serializable
internal data class FilterWire(val mode: Int, val text: String, val enable: Boolean, val id: Long?)

@Serializable
internal data class PageWire(
  val data: List<GalleryWire>,
  val prevKey: Int?,
  val nextKey: Int?,
  val itemsBefore: Int,
  val itemsAfter: Int,
)

@Serializable internal data class InitialPageWire(val itemCount: Int, val page: PageWire)

@Serializable
internal data class LoadArgs(
  val list: Int,
  val title: String?,
  val kind: Int,
  val key: Int?,
  val loadSize: Int,
  val itemCount: Int?,
)

@Serializable internal data class RefreshKeyArgs(val anchor: Int?, val initialLoadSize: Int)

@Serializable internal data class GidPage(val gid: Long, val page: Int)

@Serializable internal data class GidSlot(val gid: Long, val slot: Int)

@Serializable internal data class GidArtists(val gid: Long, val artists: List<ArtistWire>)

@Serializable internal data class KeywordLimit(val keyword: String, val limit: Int)

@Serializable internal data class ImportArgs(val source: String, val scratch: String)

@Serializable
internal data class ImportedWire(
  val labels: List<LabelWire>,
  val downloads: List<DownloadInfoWire>,
  val error: String?,
)

internal fun GalleryEntity.toWire() =
  GalleryWire(
    gid,
    token,
    title,
    titleJpn,
    thumbKey,
    category,
    posted,
    uploader,
    rating,
    simpleTags,
    pages,
    simpleLanguage,
    favoriteSlot,
  )

internal fun GalleryWire.toEntity() =
  GalleryEntity(
    gid,
    token,
    title,
    titleJpn,
    thumbKey,
    category,
    posted,
    uploader,
    rating,
    simpleTags,
    pages,
    simpleLanguage,
    favoriteSlot,
  )

internal fun DownloadEntity.toWire() = DownloadWire(gid, state, legacy, time, label)

internal fun DownloadInfo.toWire() =
  DownloadInfoWire(
    galleryInfo.toWire(),
    dirname,
    artistInfoList.map { it.artist },
    downloadInfo.toWire(),
  )

/** `DownloadsDao.joinList()` item: `@Relation` artists carry the download's `GID`. */
internal fun DownloadInfoWire.toInfo() =
  DownloadInfo(
    galleryInfo = gallery.toEntity(),
    dirname = dirname,
    artistInfoList = DownloadArtist.from(download.gid, artists),
    downloadInfo =
      DownloadEntity(download.gid, download.state, download.legacy, download.time, download.label),
  )

internal fun DownloadLabel.toWire() = LabelWire(label, position, id)

internal fun LabelWire.toLabel() = DownloadLabel(label, position, id)

internal fun QuickSearch.toWire() =
  QuickSearchWire(
    id,
    name,
    mode,
    category,
    keyword,
    advanceSearch,
    minRating,
    pageFrom,
    pageTo,
    position,
  )

internal fun QuickSearchWire.toQuickSearch() =
  QuickSearch(
    id,
    name,
    mode,
    category,
    keyword,
    advanceSearch,
    minRating,
    pageFrom,
    pageTo,
    position,
  )

internal fun Filter.toWire() = FilterWire(mode.field, text, enable, id)

/** `FilterModeConverter.toFilterMode`: `FilterMode.entries[mode]`. */
internal fun FilterWire.toFilter() = Filter(FilterMode.entries[mode], text, enable, id)
