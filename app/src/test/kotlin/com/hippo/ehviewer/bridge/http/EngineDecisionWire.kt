package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.WireTable
import com.hippo.ehviewer.bridge.gallery.GalleryUrlSite

/**
 * `crates/net/test_data/engine_decision_wire.tsv`, checked by the `eh_net::engine_decision` tests,
 * with the request `EhEngine` sends for each case.
 */
internal object EngineDecisionWire {
  val table = WireTable("engine_decision_wire")

  const val IMAGE = "https://x.hath.network/h/a/b.jpg"
  const val BOUNCE = "https://forums.e-hentai.org/bounce_login.php?b=d"

  val requests: Map<String, EngineDecisionRequest> =
    linkedMapOf(
      "response" to EngineDecisionRequest(kind = EngineDecisionKind.RESPONSE, firstSegment = "g"),
      "responseRoot" to EngineDecisionRequest(kind = EngineDecisionKind.RESPONSE),
      "responseBounce" to
        EngineDecisionRequest(
          kind = EngineDecisionKind.RESPONSE,
          firstSegment = "bounce_login.php",
        ),
      "originalImage" to
        EngineDecisionRequest(
          kind = EngineDecisionKind.ORIGINAL_IMAGE,
          location = IMAGE,
          locationFirstSegment = "h",
        ),
      "originalImageBounce" to
        EngineDecisionRequest(
          kind = EngineDecisionKind.ORIGINAL_IMAGE,
          location = BOUNCE,
          locationFirstSegment = "bounce_login.php",
        ),
      "originalImageMissing" to EngineDecisionRequest(kind = EngineDecisionKind.ORIGINAL_IMAGE),
      "torrentKey" to
        EngineDecisionRequest(kind = EngineDecisionKind.TORRENT_KEY, userId = "1234567"),
      "torrentKeySignedOut" to EngineDecisionRequest(kind = EngineDecisionKind.TORRENT_KEY),
      "archiveList" to
        EngineDecisionRequest(kind = EngineDecisionKind.ARCHIVE_LIST, site = GalleryUrlSite.PUBLIC),
      "archiveListEx" to
        EngineDecisionRequest(
          kind = EngineDecisionKind.ARCHIVE_LIST,
          site = GalleryUrlSite.EX_HENTAI,
        ),
      "favoriteCategory" to
        EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_CATEGORY, category = 3),
      "favoriteCategoryRemove" to
        EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_CATEGORY, category = -1),
      "favoriteCategoryInvalid" to
        EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_CATEGORY, category = 10),
      "favoritePacing" to EngineDecisionRequest(kind = EngineDecisionKind.FAVORITE_PACING),
    )

  fun decision(name: String): EngineDecision =
    decideEngine(requests.getValue(name), table::nativeCall)
}
