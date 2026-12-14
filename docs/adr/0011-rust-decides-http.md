# ADR 0011: Rust Decides HTTP, Android Executes the Exchange

## Status

Amended on 2026-12-14 by [ADR 0012](0012-rust-application-repository.md): the
Android executor left with the original application. The Rust decisions in
`ehviewer-net` stay; the Rust application's transport is chosen with its first
network slice. Accepted on 2026-12-13, at the start of C4. The operator chose "Rust 决策，平台执行"
(Rust decides, the platform executes) over two alternatives:
- a Rust transport (hyper/reqwest with rustls and a Rust cookie jar synced
  with WebView);
- a Rust transport over a bundled Cronet library.

This amends the transport part of
[ADR 0009](0009-compose-rendering-rust-core.md) §2. It is not permission for
production cutover, network credentials, or installing or publishing APKs.

## Context

- `ehviewer-net` already builds URLs and forms and parses every response.
- Ktor sends the requests. Its engine is the platform `HttpEngine` (Cronet, SDK
  extension S 7 and later, when the "Enable Cronet" setting is on) or OkHttp
  with the Android DNS adapter.
- Session failure classification is already Rust
  ([ADR 0003](0003-session-lifecycle.md)).
- Cookies live in WebView's `CookieManager`. They are shared with the WebView
  sign-in and the Cloudflare challenge, which is where `cf_clearance` comes from.

A Rust transport would cost three things:
- It would replace `HttpEngine`'s Chrome network stack and its TLS
  fingerprint, which the Cloudflare clearance is obtained with.
- The original "Enable Cronet" setting would no longer have any effect.
- Each ABI's APK would grow. Bundling Cronet would keep the stack but grow the
  APK more and complicate the build.

## Decision

1. **Rust decides every HTTP matter:**
   - Request plans: method, URL, headers including `User-Agent`, `Accept` and
     `Accept-Language`, body, redirect handling and timeouts.
   - Cookie policy: what a request carries, which response cookies are stored,
     and the identity, perk and clearance queries.
   - Multi-request flows and retries, and the classification and parsing of
     responses and failures.
2. **Kotlin executes one exchange.** Given a plan, Kotlin sends it on the engine
   the setting selects, as today. It returns the status, headers and body bytes,
   or the transport error. It applies no policy of its own. The engine choice
   is the user's setting, not a fallback.
3. **Cookies stay in `CookieManager`.** It is an Android object shared with
   WebView sign-in. Kotlin reads and writes raw cookie strings; Rust decides what
   they contain.
4. **A Rust transport stays possible.** It would sit behind the same plan and
   exchange contract. Choosing it later is a new decision, as for Rust rendering.

## Consequences

- Ktor's engines, the DNS adapter and the `CookieManager` adapter remain Kotlin
  effect executors. Ktor plugins that decide anything (cookies, user agent,
  default headers, redirects, timeouts) move to Rust one C4 slice at a time.
- Each slice proves its Rust decisions offline against the behaviour they
  replace. For library behaviour such as Ktor's cookie codec, that means the
  pinned library's own sources.
- TLS, HTTP/2, proxy and DNS behaviour remain the engines'. They are not
  re-implemented, and they need no Rust evidence until a Rust transport is
  chosen.
