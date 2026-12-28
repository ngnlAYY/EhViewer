# ehviewer-http

The HTTP transport. It executes the request plans of `ehviewer-net`
(`exchange::Plan`) and returns typed responses, with the cookie store, default
headers, timeouts and engine decisions the application's client applies.
Depends on `ehviewer-net`, `ehviewer-domain` and `ehviewer-locks`, and on
`rustls` and `rustls-platform-verifier` for the TLS configuration of a client
with a trust store.

## Modules

- `transport`: `Transport` (`follow_desktop_site` reads the desktop `User-Agent` choice from a source for every request), whose `send`, `fetch`, `original_image_location`
  and `stream` run a plan. A plan whose `follow_redirects` is set follows
  up to 20 `GET` redirects (never from `https` to `http`); another returns
  the first response.
- `config`: `Config`, with the production timeouts from
  `ehviewer_net::http_defaults`, the 512 KiB page limit, extra roots, a trust
  store and `Route`s that send a host's requests to another origin.
- `trust`: `TrustStore`, the certificates of the platform's trust store by
  alias. With one in `Config::trust_store`, a chain the platform verifier
  accepts must also reach a root under a `system:` alias.
- `api`: `ApiRequest`, a `POST` of a JSON object to an API endpoint, and
  `ApiKey`, the user id and key a signed request carries after its `method`
  member; `Transport::fetch_api` sends it with the login-bounce decision.
  Form posts are `Plan`s whose fields are `FieldValue::Text`.
- `jar`: `CookieJar`, the store the transport reads and writes; `MemoryJar`;
  and `ManagedJar`, the application's cookie store over a platform
  `CookieManager` (cookie strings and `Set-Cookie` headers by URL, `flush`,
  an awaited `remove_all_cookies`). `ManagedJar` also reads the site cookies of e-hentai.org
  (signed in, Cloudflare clearance).
  Each request carries `cookie::store::request_header`; each
  response's `Set-Cookie` headers, redirects included, go through
  `cookie::store::response_writes`.
- `proxy`: `ProxySource`, which names the `http` proxy of each connection as
  it is made; `Config::proxy` holds one.
- `headers`: the response's `Headers`.
- `response`: `Response` (bytes, `text()`) and `Download` (a body drained
  chunk by chunk, or `collect`ed within a limit, with no timeout).
- `pace`: `PacedBody`, a `Download` held to a connect clock and a minimum
  speed (`Timing`, `min_speed`); page downloads and the updater use it.
- `credentials`: `Credentials`, which fills a plan's sign-in fields or
  sends a bearer token as `Authorization` (`Credentials::bearer`), and prints
  `<redacted>` in `Debug`. A redirect to another origin drops the header.
- `error`: `Error`, including `MissingCredentials` for a signed request without
  its key, `NotLoggedIn`, `InsufficientGp` and
  `MissingLocation`, which `engine_decision` maps from the final URL and the
  original-image `Location`.
  `Certificate` is rustls refusing the server's certificate, apart from every
  other failure to connect.

## Client behaviour

- Header order: the plan's `Referer`, `Origin` and `Accept`,
  `Authorization`, the `http_defaults` headers (`Accept` for a plan without
  one, `Accept-Language`, `User-Agent`), `Cookie`, then the body's
  `Content-Type`. HTTP/1 names are title-cased.
- Proxy: the source of `Config::proxy`; without one, reqwest's choice from the
  environment variables. A pooled connection keeps the route it was made with.
  No proxy credentials are sent.
- Timeouts: 10 s for a whole page read, redirects and body included, and none
  for connecting or reading; `stream` has none.
- Libraries: reqwest 0.13 over rustls with HTTP/2; gzip, deflate and
  brotli bodies are decoded and advertised. Names resolve through the system resolver, which returns IPv4 and
  IPv6 addresses.
- Form bodies use URL-parameter encoding with `+` for spaces; a JSON body is
  `application/json`, written member by member in the request's order.
- A `Route` changes only the connection: cookies, `Referer`, `Origin`, the
  login-bounce decision and `Response::url` see the request's own URL, so
  tests serve the site's hosts from loopback servers. Pages are read
  as bytes; only a missing original-image `Location` reads text.
- `MemoryJar` serves a cookie to its host and the `Domain` hosts below it; it
  ignores paths, `Secure` and expiry dates. `clear` removes every cookie.

## Android

TLS trust comes from `rustls-platform-verifier`, which calls the Android trust
manager through JNI. A chain it accepts must also reach a system root, checked
by rustls's WebPKI verifier against the `system:` entries of `AndroidCAStore`
(module `trust`, `Config::trust_store`), so a user-installed root is refused,
as by the application's `WebView`. The second check builds its path from the
certificates the server sends and is stricter than the platform: it also
refuses a chain whose server leaves out an intermediate that the platform
remembers from an earlier connection, an intermediate whose extended key usage
lacks server authentication, an RSA key under 2048 bits and an unknown critical
extension.
The system roots are read at the first chain the platform verifier accepts and
kept; a read that fails or finds none refuses the connection and is tried again.
A refused certificate is `Error::Certificate`; a store that cannot be read is a
connect error.

`ehviewer-android` provides the JNI access, lists the certificate store,
initializes the verifier at startup in `apps/ehviewer`, and implements
`CookieManager` over `android.webkit.CookieManager`; the verifier's Java
classes come from the `org.rustls:rustls-platform-verifier` artifact that
`client/android/build.gradle.kts` depends on. `rustls-platform-verifier` panics
at the first handshake when it was not initialized.
`Config::extra_roots` stays empty on Android: the platform verifier takes added
roots on the other platforms only, and with any the client is not built.

## Checks

Tests run against loopback servers on `127.0.0.1` (plain HTTP, and HTTPS with
a generated self-signed root); none reaches another host.
