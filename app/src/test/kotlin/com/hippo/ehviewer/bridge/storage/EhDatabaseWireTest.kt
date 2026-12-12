package com.hippo.ehviewer.bridge.storage

import com.ehviewer.core.database.model.DownloadArtist
import com.ehviewer.core.database.model.DownloadLabel
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.database.model.QuickSearch
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

/** The goldens of eh_ffi's `jvm/eh_database/wire/tests.rs`: both sides write the same bytes. */
class EhDatabaseWireTest {
  @Test
  fun rowsEncodeToTheRustGoldens() {
    assertEquals(GALLERY, hex(rustCbor.encodeToByteArray(gallery(3.3f))))
    assertEquals(DOWNLOAD_INFO, hex(rustCbor.encodeToByteArray(downloadInfo())))
    assertEquals(LABEL, hex(rustCbor.encodeToByteArray(LabelWire("Lab", 1, 7))))
    assertEquals(QUICK_SEARCH, hex(rustCbor.encodeToByteArray(quickSearch())))
    assertEquals(FILTER, hex(rustCbor.encodeToByteArray(FilterWire(5, "t", false, 9))))
    assertEquals(GROUP, hex(rustCbor.encodeToByteArray(GroupCountWire(null, 2))))
    assertEquals(ARTIST, hex(rustCbor.encodeToByteArray(ArtistWire(1_234_567, "kapuri"))))
  }

  @Test
  fun rustGoldensDecodeIncludingHalfFloats() {
    assertEquals(gallery(3.3f), rustCbor.decodeFromByteArray<GalleryWire>(unhex(GALLERY)))
    // Rust writes 4.5 as a half (0xf94480); Kotlin writes a single.
    assertEquals(gallery(4.5f), rustCbor.decodeFromByteArray<GalleryWire>(unhex(GALLERY_HALF)))
    assertEquals(
      GALLERY_HALF.replace("f94480", "fa40900000"),
      hex(rustCbor.encodeToByteArray(gallery(4.5f))),
    )
    assertEquals(
      downloadInfo(),
      rustCbor.decodeFromByteArray<DownloadInfoWire>(unhex(DOWNLOAD_INFO)),
    )
    assertEquals(quickSearch(), rustCbor.decodeFromByteArray<QuickSearchWire>(unhex(QUICK_SEARCH)))
    assertNull(rustCbor.decodeFromByteArray<GalleryWire?>(unhex("f6")))
  }

  @Test
  fun entitiesMapLikeRoomRows() {
    val entity = gallery(3.3f).toEntity()
    assertEquals(gallery(3.3f), entity.toWire())
    assertEquals(-2, entity.favoriteSlot)
    val info = downloadInfo().toInfo()
    // `@Relation` artists carry the download's GID.
    assertEquals(listOf(DownloadArtist(1_234_567, "kapuri")), info.artistInfoList)
    assertEquals(downloadInfo(), info.toWire())
    assertEquals(DownloadLabel("Lab", 1, 7), LabelWire("Lab", 1, 7).toLabel())
    assertEquals(LabelWire("Lab", 1, 7), DownloadLabel("Lab", 1, 7).toWire())
    val search = quickSearch().toQuickSearch()
    assertEquals(QuickSearch(null, "Q", 1, 2, "k", 3, 4, 5, 6, 7), search)
    assertEquals(quickSearch(), search.toWire())
    FilterMode.entries.forEach { mode ->
      val filter = Filter(mode, "t", true, 4)
      assertEquals(filter, filter.toWire().toFilter())
      assertEquals(mode.ordinal, filter.toWire().mode)
    }
  }

  private fun gallery(rating: Float) =
    GalleryWire(
      gid = 1_234_567,
      token = "0a1b2c3d4e",
      title = "Title Σ",
      titleJpn = null,
      thumbKey = "ab/cd",
      category = 2,
      posted = "2026-12-12 10:28",
      uploader = null,
      rating = rating,
      simpleTags = listOf("f:a", "m:b"),
      pages = 13,
      simpleLanguage = "ZH",
      favoriteSlot = -2,
    )

  private fun downloadInfo() =
    DownloadInfoWire(
      gallery(3.3f),
      "1234567-Title",
      listOf("kapuri"),
      DownloadWire(1_234_567, 3, 0, 1_797_079_013_446, null),
    )

  private fun quickSearch() = QuickSearchWire(null, "Q", 1, 2, "k", 3, 4, 5, 6, 7)

  private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

  private fun unhex(text: String) =
    ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

  private companion object {
    const val GALLERY =
      "ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520" +
        "cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f" +
        "7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67fa40" +
        "5333336a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e" +
        "6775616765625a486c6661766f72697465536c6f7421"
    const val GALLERY_HALF =
      "ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520" +
        "cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f" +
        "7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67f944" +
        "806a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e6775" +
        "616765625a486c6661766f72697465536c6f7421"
    const val DOWNLOAD_INFO =
      "a46767616c6c657279ad636769641a0012d68765746f6b656e6a3061316232633364346565746974" +
        "6c65685469746c6520cea3687469746c654a706ef6687468756d624b65796561622f636468636174" +
        "65676f72790266706f7374656470323032362d31322d31322031303a32386875706c6f61646572f6" +
        "66726174696e67fa405333336a73696d706c65546167738263663a61636d3a626570616765730d6e" +
        "73696d706c654c616e6775616765625a486c6661766f72697465536c6f7421676469726e616d656d" +
        "313233343536372d5469746c65676172746973747381666b617075726968646f776e6c6f6164a563" +
        "6769641a0012d68765737461746503666c6567616379006474696d651b000001a26a419846656c61" +
        "62656cf6"
    const val LABEL = "a3656c6162656c634c616268706f736974696f6e0162696407"
    const val QUICK_SEARCH =
      "aa626964f6646e616d656151646d6f6465016863617465676f727902676b6579776f7264616b6d61" +
        "6476616e636553656172636803696d696e526174696e6704687061676546726f6d05667061676554" +
        "6f0668706f736974696f6e07"
    const val FILTER = "a4646d6f6465056474657874617466656e61626c65f462696409"
    const val GROUP = "a2636b6579f665636f756e7402"
    const val ARTIST = "a2636769641a0012d68766617274697374666b6170757269"
  }
}
