package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.DetailEffect.ASK_DOCUMENT
import com.hippo.ehviewer.bridge.screen.DetailEffect.ASK_TAGS
import com.hippo.ehviewer.bridge.screen.DetailEffect.CACHE_DETAIL
import com.hippo.ehviewer.bridge.screen.DetailEffect.CLEAR_CACHE
import com.hippo.ehviewer.bridge.screen.DetailEffect.CLEAR_ERROR
import com.hippo.ehviewer.bridge.screen.DetailEffect.CONFIRM_CLEAR
import com.hippo.ehviewer.bridge.screen.DetailEffect.DELETE_DOCUMENT
import com.hippo.ehviewer.bridge.screen.DetailEffect.EXPORT_ARCHIVE
import com.hippo.ehviewer.bridge.screen.DetailEffect.FETCH_DETAIL
import com.hippo.ehviewer.bridge.screen.DetailEffect.FORGET_CACHED
import com.hippo.ehviewer.bridge.screen.DetailEffect.OFFER_READ_FROM
import com.hippo.ehviewer.bridge.screen.DetailEffect.OPEN_BROWSER
import com.hippo.ehviewer.bridge.screen.DetailEffect.OPEN_READER
import com.hippo.ehviewer.bridge.screen.DetailEffect.PRELOAD_PREVIEWS
import com.hippo.ehviewer.bridge.screen.DetailEffect.RECORD_HISTORY
import com.hippo.ehviewer.bridge.screen.DetailEffect.RECORD_LISTED
import com.hippo.ehviewer.bridge.screen.DetailEffect.REMEMBER_LINK
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_CLEARED
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_DOWNLOAD_FIRST
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_EXPORTED
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_EXPORT_FAILED
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_SIGN_IN_FIRST
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_VOTED
import com.hippo.ehviewer.bridge.screen.DetailEffect.SAY_VOTE_FAILED
import com.hippo.ehviewer.bridge.screen.DetailEffect.SHARE_LINK
import com.hippo.ehviewer.bridge.screen.DetailEffect.SHOW_DETAIL
import com.hippo.ehviewer.bridge.screen.DetailEffect.SHOW_ERROR
import com.hippo.ehviewer.bridge.screen.DetailEffect.SHOW_LISTED
import com.hippo.ehviewer.bridge.screen.DetailEffect.VOTE_TAGS
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class GalleryDetailScreenBridgeTest {
  private val wire = GalleryDetailScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<DetailRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planGalleryDetail(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(37, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val listed = DetailRequest(action = DetailAction.DETAIL_FETCHED, failed = true, listed = true)
    assertEquals(wire.request("fetchFailedListed"), rustCbor.encodeToByteArray(listed).hex())
    val picked = DetailRequest(action = DetailAction.DOCUMENT_PICKED, chosen = true, dirname = true)
    assertEquals(wire.request("documentPicked"), rustCbor.encodeToByteArray(picked).hex())
  }

  @Test
  fun theLoadWaitsForNoDetailAndNoErrorAndTakesTheCacheFirst() {
    assertEquals(listOf(FETCH_DETAIL), effects("loadFetch"))
    assertEquals(listOf(RECORD_HISTORY, SHOW_DETAIL), effects("loadCached"))
    assertEquals(emptyList(), effects("loadShown"))
    assertEquals(emptyList(), effects("loadFailed"))
    assertEquals(listOf(CACHE_DETAIL, RECORD_HISTORY, SHOW_DETAIL), effects("fetched"))
    assertEquals(listOf(RECORD_LISTED, SHOW_ERROR), effects("fetchFailedListed"))
    assertEquals(listOf(SHOW_ERROR), effects("fetchFailedLinked"))
    assertEquals(listOf(PRELOAD_PREVIEWS), effects("shownPreload"))
    assertEquals(emptyList(), effects("shown"))
    assertEquals(listOf(CLEAR_ERROR), effects("retry"))
  }

  @Test
  fun tagsNeedThePageAndASignedInUser() {
    assertEquals(listOf(SHARE_LINK, REMEMBER_LINK), effects("share"))
    assertEquals(emptyList(), effects("addTagUnloaded"))
    assertEquals(listOf(SAY_SIGN_IN_FIRST), effects("addTagGuest"))
    assertEquals(listOf(ASK_TAGS), effects("addTag"))
    assertEquals(listOf(VOTE_TAGS), effects("tagsChosen"))
    assertEquals(emptyList(), effects("tagsEmpty"))
    assertEquals(listOf(CACHE_DETAIL, SHOW_DETAIL, SAY_VOTED), effects("voted"))
    assertEquals(listOf(SAY_VOTE_FAILED), effects("voteFailed"))
  }

  @Test
  fun theMenuRefreshesClearsOpensAndExports() {
    assertEquals(listOf(FORGET_CACHED, SHOW_LISTED, CLEAR_ERROR), effects("refresh"))
    assertEquals(emptyList(), effects("clearUnloaded"))
    assertEquals(listOf(CONFIRM_CLEAR), effects("clear"))
    assertEquals(listOf(CLEAR_CACHE, SAY_CLEARED), effects("clearConfirmed"))
    assertEquals(listOf(OPEN_BROWSER), effects("browser"))
    assertEquals(listOf(SAY_DOWNLOAD_FIRST), effects("exportUnfinished"))
    assertEquals(listOf(ASK_DOCUMENT), effects("export"))
    assertEquals(listOf(EXPORT_ARCHIVE), effects("documentPicked"))
    assertEquals(emptyList(), effects("documentDismissed"))
    assertEquals(emptyList(), effects("documentNoDirname"))
    assertEquals(listOf(SAY_EXPORTED), effects("exported"))
    assertEquals(listOf(DELETE_DOCUMENT, SAY_EXPORT_FAILED), effects("exportFailed"))
  }

  @Test
  fun onlyALinkToAPageOffersToReadFromIt() {
    assertEquals(listOf(OFFER_READ_FROM), effects("contentLinked"))
    assertEquals(emptyList(), effects("content"))
    assertEquals(listOf(OPEN_READER), effects("readFrom"))
    assertEquals(emptyList(), effects("readFromDismissed"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFact", "badGuest")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = DetailRequest(action = DetailAction.BROWSER_PICKED)
    fun answer(
      version: Int,
      module: String,
      effects: List<DetailEffect> = listOf(OPEN_BROWSER),
    ): GalleryDetailCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, DetailPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryDetail(request, answer(1, "galleryDetail"))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryDetail(request, answer(2, "galleryDetailScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryDetail(
        request,
        answer(1, "galleryDetailScreen", listOf(OPEN_BROWSER, OPEN_BROWSER)),
      )
    }
    assertEquals(
      listOf(OPEN_BROWSER),
      planGalleryDetail(request, answer(1, "galleryDetailScreen")),
    )
  }
}
