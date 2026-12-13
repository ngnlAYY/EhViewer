package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustError
import com.hippo.ehviewer.bridge.RustErrorKind
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.gallery.GalleryUrlSite
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class EngineDecisionBridgeTest {
  private val call = EngineDecisionWire.table::nativeCall

  @Test
  fun encodesEachRequestAsTheRustTableDoes() {
    assertEquals(EngineDecisionWire.table.names, EngineDecisionWire.requests.keys.toList())
    EngineDecisionWire.requests.forEach { (name, request) ->
      assertEquals(
        EngineDecisionWire.table.request(name),
        rustCbor.encodeToByteArray(request).hex(),
        name,
      )
    }
  }

  @Test
  fun decodesTheRustDecisions() {
    assertEquals(
      EngineDecision(
        kind = EngineDecisionKind.TORRENT_KEY,
        outcome = EngineOutcome.FETCH,
        text = "1234567x",
      ),
      EngineDecisionWire.decision("torrentKey"),
    )
    assertEquals(
      EngineDecision(kind = EngineDecisionKind.FAVORITE_PACING, millis = 1000),
      EngineDecisionWire.decision("favoritePacing"),
    )
    assertEquals(
      EngineDecision(
        kind = EngineDecisionKind.FAVORITE_CATEGORY,
        outcome = EngineOutcome.INVALID,
        text = "Invalid dstCat: 10",
      ),
      EngineDecisionWire.decision("favoriteCategoryInvalid"),
    )
  }

  @Test
  fun helpersReadTheirOutcomes() {
    assertEquals(EngineOutcome.PARSE, decideResponse("g", call))
    assertEquals(EngineOutcome.PARSE, decideResponse(null, call))
    assertEquals(EngineOutcome.NOT_LOGGED_IN, decideResponse("bounce_login.php", call))
    assertEquals(
      EngineOutcome.LOCATION,
      decideOriginalImage(EngineDecisionWire.IMAGE, "h", call),
    )
    assertEquals(
      EngineOutcome.INSUFFICIENT_GP,
      decideOriginalImage(EngineDecisionWire.BOUNCE, "bounce_login.php", call),
    )
    assertEquals(EngineOutcome.MISSING_LOCATION, decideOriginalImage(null, null, call))
    assertEquals("1234567x", torrentKeyPrefix("1234567", call))
    assertNull(torrentKeyPrefix(null, call))
    assertFalse(archiveListNeedsFunds(GalleryUrlSite.PUBLIC, call))
    assertTrue(archiveListNeedsFunds(GalleryUrlSite.EX_HENTAI, call))
    assertNull(favoriteCategoryError(3, call))
    assertNull(favoriteCategoryError(-1, call))
    assertEquals("Invalid dstCat: 10", favoriteCategoryError(10, call))
    assertEquals(1000, favoriteAddIntervalMillis(call))
  }

  private fun respond(envelope: ApiEnvelope<EngineDecision>): (ByteBuffer, Int) -> ByteArray =
    { _, _ ->
      rustCbor.encodeToByteArray(envelope)
    }

  private fun ok(decision: EngineDecision) =
    respond(ApiEnvelope(version = 1, module = "engineDecision", payload = decision))

  @Test
  fun validatesTheEnvelope() {
    val request = EngineDecisionWire.requests.getValue("favoritePacing")
    val decision = EngineDecision(kind = EngineDecisionKind.FAVORITE_PACING, millis = 1000)
    var seen: EngineDecisionRequest? = null
    assertEquals(
      decision,
      decideEngine(request) { buffer, size ->
        val bytes = ByteArray(size)
        buffer.get(bytes)
        seen = rustCbor.decodeFromByteArray<EngineDecisionRequest>(bytes)
        rustCbor.encodeToByteArray(
          ApiEnvelope(version = 1, module = "engineDecision", payload = decision)
        )
      },
    )
    assertEquals(request, seen)
    for (bad in
      listOf(
        ApiEnvelope(version = 1, module = "other", payload = decision),
        ApiEnvelope(version = 2, module = "engineDecision", payload = decision),
        ApiEnvelope(
          version = 1,
          module = "engineDecision",
          payload = decision.copy(kind = EngineDecisionKind.RESPONSE),
        ),
      )) {
      assertFailsWith<IllegalArgumentException> { decideEngine(request, respond(bad)) }
    }
    val failure =
      assertFailsWith<RustFailureException> {
        decideEngine(
          request,
          respond(
            ApiEnvelope(
              version = 1,
              module = "engineDecision",
              error = RustError(RustErrorKind.ERROR, "x"),
            )
          ),
        )
      }
    assertEquals(RustError(RustErrorKind.ERROR, "x"), failure.failure)
  }

  @Test
  fun helpersRefuseOutcomesTheyCannotAct() {
    fun of(
      kind: EngineDecisionKind,
      outcome: EngineOutcome?,
      text: String? = null,
      millis: Long? = null,
    ) = ok(EngineDecision(kind = kind, outcome = outcome, text = text, millis = millis))
    val response = EngineDecisionKind.RESPONSE
    assertFailsWith<IllegalArgumentException> { decideResponse("g", of(response, null)) }
    assertFailsWith<IllegalArgumentException> {
      decideResponse("g", of(response, EngineOutcome.FETCH))
    }
    assertFailsWith<IllegalArgumentException> {
      decideOriginalImage(null, null, of(EngineDecisionKind.ORIGINAL_IMAGE, EngineOutcome.PARSE))
    }
    val torrent = EngineDecisionKind.TORRENT_KEY
    assertFailsWith<IllegalArgumentException> {
      torrentKeyPrefix("1", of(torrent, EngineOutcome.FETCH))
    }
    assertFailsWith<IllegalArgumentException> {
      torrentKeyPrefix("1", of(torrent, EngineOutcome.VALID))
    }
    assertFailsWith<IllegalArgumentException> {
      archiveListNeedsFunds(
        GalleryUrlSite.PUBLIC,
        of(EngineDecisionKind.ARCHIVE_LIST, EngineOutcome.VALID),
      )
    }
    val category = EngineDecisionKind.FAVORITE_CATEGORY
    assertFailsWith<IllegalArgumentException> {
      favoriteCategoryError(10, of(category, EngineOutcome.INVALID))
    }
    assertFailsWith<IllegalArgumentException> {
      favoriteCategoryError(10, of(category, EngineOutcome.SKIP))
    }
    val pacing = EngineDecisionKind.FAVORITE_PACING
    assertFailsWith<IllegalArgumentException> {
      favoriteAddIntervalMillis(of(pacing, EngineOutcome.VALID, millis = 1))
    }
    assertFailsWith<IllegalArgumentException> { favoriteAddIntervalMillis(of(pacing, null)) }
    assertFailsWith<IllegalArgumentException> {
      favoriteAddIntervalMillis(of(pacing, null, millis = -1))
    }
    assertEquals(0, favoriteAddIntervalMillis(of(pacing, null, millis = 0)))
  }
}
