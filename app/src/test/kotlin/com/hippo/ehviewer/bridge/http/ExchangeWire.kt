package com.hippo.ehviewer.bridge.http

import com.hippo.ehviewer.bridge.WireTable
import com.hippo.ehviewer.bridge.gallery.GalleryUrlSite

/**
 * `crates/net/test_data/exchange_wire.tsv`, checked by the `eh_net::exchange` tests, with the
 * request `EhEngine` sends for each case.
 */
internal object ExchangeWire {
  val table = WireTable("exchange_wire")

  private fun request(
    kind: ExchangeKind,
    site: GalleryUrlSite = GalleryUrlSite.PUBLIC,
    url: String? = null,
    referer: String? = null,
    location: String? = null,
    gid: Long = 0,
    token: String = "",
  ) =
    ExchangeRequest(
      kind = kind,
      site = site,
      url = url,
      referer = referer,
      location = location,
      gid = gid,
      token = token,
    )

  private val ex = GalleryUrlSite.EX_HENTAI

  val requests: Map<String, ExchangeRequest> =
    linkedMapOf(
      "originalImage" to
        request(
          ExchangeKind.ORIGINAL_IMAGE,
          url = "https://e-hentai.org/fullimg/12/1/x/a.jpg",
          referer = "https://e-hentai.org/s/abc/12-1",
        ),
      "multiPageViewer" to request(ExchangeKind.MULTI_PAGE_VIEWER, gid = 12, token = "abc"),
      "multiPageViewerEx" to request(ExchangeKind.MULTI_PAGE_VIEWER, ex, gid = 12, token = "abc"),
      "torrentList" to request(ExchangeKind.TORRENT_LIST, gid = 12, token = "abc"),
      "home" to request(ExchangeKind.HOME),
      "funds" to request(ExchangeKind.FUNDS),
      "news" to request(ExchangeKind.NEWS),
      "forums" to request(ExchangeKind.FORUMS),
      "profile" to
        request(ExchangeKind.PROFILE, url = "https://forums.e-hentai.org/index.php?showuser=1"),
      "userConfig" to request(ExchangeKind.USER_CONFIG),
      "userConfigEx" to request(ExchangeKind.USER_CONFIG, ex),
      "galleryPage" to
        request(
          ExchangeKind.GALLERY_PAGE,
          url = "https://e-hentai.org/s/def/12-1",
          gid = 12,
          token = "abc",
        ),
      "galleryList" to
        request(ExchangeKind.GALLERY_LIST, url = "https://e-hentai.org/?f_search=a+b"),
      "galleryListEx" to request(ExchangeKind.GALLERY_LIST, ex, url = "https://exhentai.org/"),
      "galleryDetail" to
        request(ExchangeKind.GALLERY_DETAIL, url = "https://e-hentai.org/g/12/abc/"),
      "previews" to request(ExchangeKind.PREVIEWS, url = "https://e-hentai.org/g/12/abc/?p=1"),
      "favorites" to request(ExchangeKind.FAVORITES, url = "https://e-hentai.org/favorites.php"),
      "favoriteNote" to request(ExchangeKind.FAVORITE_NOTE, gid = 12, token = "abc"),
      "signIn" to request(ExchangeKind.SIGN_IN),
      "resetImageLimits" to request(ExchangeKind.RESET_IMAGE_LIMITS),
      "commentResult" to
        request(ExchangeKind.COMMENT_RESULT, url = "https://e-hentai.org/g/12/abc/"),
      "commentResultMoved" to
        request(
          ExchangeKind.COMMENT_RESULT,
          url = "https://e-hentai.org/g/12/abc/",
          location = "https://e-hentai.org/g/12/abc/?hc=1",
        ),
    )

  fun plan(name: String): ExchangePlan = planExchange(requests.getValue(name), table::nativeCall)
}
