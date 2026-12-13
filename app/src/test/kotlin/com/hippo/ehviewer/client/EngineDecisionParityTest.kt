package com.hippo.ehviewer.client

import com.hippo.ehviewer.bridge.gallery.GalleryUrlSite
import com.hippo.ehviewer.bridge.http.EngineDecisionWire
import com.hippo.ehviewer.bridge.http.EngineOutcome
import com.hippo.ehviewer.bridge.http.archiveListNeedsFunds
import com.hippo.ehviewer.bridge.http.decideOriginalImage
import com.hippo.ehviewer.bridge.http.decideResponse
import com.hippo.ehviewer.bridge.http.favoriteAddIntervalMillis
import com.hippo.ehviewer.bridge.http.favoriteCategoryError
import com.hippo.ehviewer.bridge.http.torrentKeyPrefix
import io.ktor.http.Url
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The decisions `EhEngine` made in Kotlin before C4 slice 5 (copied from 1f4de8e36), against the
 * Rust ones for the facts Ktor gives it. The wire table answers every request.
 */
class EngineDecisionParityTest {
  private val call = EngineDecisionWire.table::nativeCall

  private val Url.legacyIsLogin
    get() = segments.firstOrNull() == "bounce_login.php"

  /** The original-image outcome: "missing", "gp" or the location returned. */
  private fun legacyOriginalImage(location: String?): String {
    location ?: return "missing"
    if (Url(location).legacyIsLogin) return "gp"
    return location
  }

  private fun originalImage(location: String?): String =
    when (decideOriginalImage(location, location?.let { Url(it).segments.firstOrNull() }, call)) {
      EngineOutcome.MISSING_LOCATION -> "missing"
      EngineOutcome.INSUFFICIENT_GP -> "gp"
      else -> checkNotNull(location)
    }

  @Test
  fun responsesBounceAsBefore() {
    for ((url, name) in
      listOf(
        "https://e-hentai.org/g/12/abc/" to "response",
        "https://e-hentai.org/" to "responseRoot",
        "https://forums.e-hentai.org/bounce_login.php?b=d&bt=1-1" to "responseBounce",
      )) {
      val parsed = Url(url)
      val segment = parsed.segments.firstOrNull()
      assertEquals(EngineDecisionWire.requests.getValue(name).firstSegment, segment, url)
      assertEquals(
        parsed.legacyIsLogin,
        decideResponse(segment, call) == EngineOutcome.NOT_LOGGED_IN,
        url,
      )
    }
  }

  @Test
  fun originalImagesResolveAsBefore() {
    for (location in listOf(EngineDecisionWire.IMAGE, EngineDecisionWire.BOUNCE, null)) {
      assertEquals(legacyOriginalImage(location), originalImage(location), location)
    }
  }

  @Test
  fun theRestDecideAsBefore() {
    val key = "abcdef"
    for (id in listOf("1234567", null)) {
      assertEquals(id?.let { "${it}x$key" }, torrentKeyPrefix(id, call)?.let { "$it$key" })
    }
    for (site in GalleryUrlSite.entries) {
      assertEquals(site == GalleryUrlSite.EX_HENTAI, archiveListNeedsFunds(site, call))
    }
    for (dstCat in listOf(3, -1, 10)) {
      val legacy = if (dstCat != -1 && dstCat !in 0..9) "Invalid dstCat: $dstCat" else null
      assertEquals(legacy, favoriteCategoryError(dstCat, call))
    }
    assertEquals(1000, favoriteAddIntervalMillis(call))
  }
}
