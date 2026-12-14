# ehviewer-http

The HTTP transport. It executes the request plans of `ehviewer-net`
(`exchange::Plan`) and returns typed responses, with the cookie store, default
headers, timeouts and engine decisions the application's client applies.
Depends on `ehviewer-net`.

## Modules

- `transport`: `Transport`, whose `send`, `fetch`, `original_image_location`
  and `stream` run a plan. A plan's `follow_redirects` selects the client
  that follows up to 20 `GET` redirects (never from `https` to `http`) or
  the one that returns the first response.
- `config`: `Config`, with the production timeouts from
  `ehviewer_net::http_defaults`, the 512 KiB page limit and extra roots.
- `jar`: `CookieJar`, the store the platform's cookie manager implements, and
  `MemoryJar`. Each request carries `cookie::store::request_header`; each
  response's `Set-Cookie` headers, redirects included, go through
  `cookie::store::response_writes`.
- `headers`: the ordered request header list the default edits apply to, and
  the response's `Headers`.
- `response`: `Response` (bytes, `text()`) and `Download` (a body drained
  chunk by chunk, with no timeout).
- `credentials`: `Credentials`, which fills a plan's sign-in fields and
  prints `<redacted>` in `Debug`.
- `error`: `Error`, including `NotLoggedIn`, `InsufficientGp` and
  `MissingLocation`, which `engine_decision` maps from the final URL and the
  original-image `Location`.

## Client behaviour

- Header order: the plan's `Referer` and `Origin`, the `http_defaults` edits
  (`Accept`, `Accept-Language`, `User-Agent`), `Cookie`, then a form's
  `Content-Type`. HTTP/1 names are title-cased.
- Timeouts: 10 s for a whole page read, redirects and body included, and none
  for connecting or reading; `stream` has none.
- Libraries: reqwest 0.13 over rustls with HTTP/2; gzip, deflate and
  brotli bodies are decoded and advertised. Names resolve through the system resolver, which returns IPv4 and
  IPv6 addresses.
- Form bodies use URL-parameter encoding with `+` for spaces. Pages are read
  as bytes; only a missing original-image `Location` reads text.
- `MemoryJar` serves a cookie to its host and the `Domain` hosts below it; it
  ignores paths, `Secure` and expiry dates.

## Android trust store

Trust comes from `rustls-platform-verifier`, which calls the Android trust
manager through JNI. The Android adapter must, before it builds the first
`Transport`:

1. Add the `org.rustls:rustls-platform-verifier` Maven artifact, at the version
   of the `rustls-platform-verifier-android` package in `Cargo.lock`, to the
   APK's DEX and keep its classes under R8.
2. Call `rustls_platform_verifier::android::init_with_env` with the JNI
   environment and the application `Context` once, on a thread attached to the
   JVM.

Without it a TLS handshake fails with `Error::Connect`. `Config::extra_roots`
adds DER roots to the platform's.

## Checks

Tests run against loopback servers on `127.0.0.1` (plain HTTP, and HTTPS with
a generated self-signed root); none reaches another host. The coverage gate
requires 95% line and function coverage per source file.
