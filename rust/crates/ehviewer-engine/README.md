# ehviewer-engine

The site engine. Each operation of the application against the gallery site
(sign-in, pages, lists, favorites, comments, rating, votes, archives, torrents,
the reader's page and image requests) builds its plan with `ehviewer-net`,
sends it with `ehviewer-http`, applies the engine decisions and returns the
parsed domain page or a typed [`Error`]. Depends on `ehviewer-domain`,
`ehviewer-net` and `ehviewer-http`.

## Modules

- `engine`: `Engine`, a cloneable handle over one `Transport` and its cookie
  jar (`follow_desktop_site` makes every request read the desktop
  `User-Agent` choice from a source); the page read and the failure classification every operation shares.
- `ParseErrorSink` (in `engine`): the application's receiver of the cause and
  body of a response that fails to parse; `Engine::set_parse_error_sink`
  installs it for every clone, and the classification calls it before it
  returns `Error::ParseFailure`.
- `VersionSink` (in `engine`): the application's receiver of what the site's
  answers tell about newer versions of galleries;
  `Engine::set_version_sink` installs it for every clone. The metadata fill,
  the detail read and the version check report to it.
- `error`: `Error`, built on `ehviewer_domain::session::Failure`.
- `account`: sign-in, profile, favorite-category settings, image limits and
  their reset, news.
- `catalog`: gallery list, detail, previews, favorites page and note, the
  metadata fill of a list, and the check for newer versions
  (`Engine::versions`, one request of at most 25 galleries).
- `favorites`: single and bulk favorite changes, favorites added one by one.
  A change (favorites, quota reset, archive request) counts as taken for a 2xx
  page only, and a comment post for a 2xx or redirect status.
- `feedback`: comment, rating, comment vote and tag vote.
- `reader`: original image location, page tokens, reader pages (HTML and API)
  and gallery tokens.
- `transfers`: torrent list and key, archive list and download.

The steps the application runs around these calls (filters, database overlays,
history, local favorites, the event notice) are in `ehviewer-data`.

## Behaviour

- A response is read only after the login-bounce decision; an empty body, a
  Cloudflare `cf-mitigated: challenge` and a non-2xx status are classified by
  `session::classify_failure` before a parser's own failure is reported.
- `Engine::versions` takes a plain-text answer for the site's ban notice and
  lists the galleries the site refuses (a wrong token) beside what it tells
  about the others.
- Operations that wait use the net policies: 1 s between favorites added one by
  one, 1 s before the second archive attempt, 5 s between metadata waves of
  five requests of 25 galleries.
- `user_config` on `exhentai.org` makes two attempts and reports the second's
  failure.
- The archive list of `exhentai.org` requests the funds and archive pages
  together and reports the funds page's failure when both fail.
- `Error::key` names the catalog string of an IP ban (empty response from the
  public site), of the archive refusals (no H@H client, insufficient funds),
  of a parse failure and of a refused server certificate. The `Display` text
  of the IP ban and of the parse failure is the base locale's. The Sad Panda
  text of `exhentai.org` is a fixed message.
- Sign-in fields come from `ehviewer_http::Credentials` and the signed API
  requests from `ehviewer_http::ApiKey`; neither is stored.

## Checks

Tests run every operation against loopback servers on `127.0.0.1` that serve
the parser fixtures of `ehviewer-net`: `Config::routes` sends the site's hosts
to them, so no request leaves the machine. Each operation has a success test
and one for each failure it maps.
