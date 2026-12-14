# Ktor cookie codec oracle

Synthetic evidence that `ehviewer_net::cookie` parses and renders cookies as Ktor
3.5.0, the application's HTTP client, does.

`Oracle.java` runs each line of `inputs.tsv` through the pinned `ktor-http`
3.5.0 (with `ktor-utils`, `ktor-io`, kotlinx-io 0.9.0,
kotlinx-serialization-core 1.11.0 and the Kotlin 2.4.0 stdlib) on the host JDK.
`verify.py` writes the results to
`crates/ehviewer-net/test_data/ktor_cookies.tsv`.

Each line is `op`, input, then outputs, separated by tabs. Text is escaped:
`\\`, `\t`, `\n`, `\r`, and `\uXXXX` for every other UTF-16 unit outside
U+0020 to U+007E.

| `op` | Outputs |
| --- | --- |
| `encode` | `encodeURLParameter(spaceToPlus = true)` |
| `decode` | `ok:` and `decodeURLQueryComponent(plusIsSpace = true)`, or `err:<class>:<message>` |
| `encval:<ENC>`, `decval:<ENC>` | `encodeCookieValue`, `decodeCookieValue`, as `ok:` or `err:` |
| `date` | `+` and `toHttpDate()` of `fromCookieToGmtDate()`; `~` when it throws; `hang` after 5 s |
| `client` | name and value of each `parseClientCookiesHeader(skipEscaped = true)` entry, `=>`, then the header `HttpCookies` sends (each as a URI-encoded `renderCookieHeader`, joined by `; `), or `~` for none |
| `split` | the parts of `splitSetCookieHeader` |
| `setcookie` | `!<class>:<message>` when a part fails to parse; otherwise per cookie: name, value, encoding, max-age, expires, domain and path (`+value` or `~`), secure, httpOnly, the extension count, each extension's key and value, and `renderSetCookieHeader` as `ok:` or `err:` |
| `digits` | the first code point of each BMP block that `Character.digit(c, 10)` reads as 0 to 9, the digits `Long.parseLong` accepts for `Max-Age` |

Inputs: the cookies the application handles (`ipb_member_id`, `ipb_pass_hash`,
`igneous`, `sk`, `cf_clearance`, with `Expires`, `Max-Age`, `Domain`,
`Path`, `Secure`, `HttpOnly`, `Partitioned`) and the codec's edges: escapes
and malformed UTF-8, every encoding and its errors, Base64 padding rules, the
RFC 6265 date grammar and each HTTP date format, lenient calendar fields,
Julian dates before 15 October 1582 and years that wrap Java's millisecond
count, quoting, repeated and `$`-prefixed names, folded headers, attribute
names in any case (with U+0130 and U+212A), `Max-Age` signs, overflow and
non-ASCII digits, and non-ASCII white space. 313 cases.

The tests of each module of `ehviewer_net::cookie` replay the operations it owns
(`corpus.rs`). Where Android's runtime differs from the host JDK, or Ktor never
returns, the replay holds the port's answer as a known difference and checks
that the oracle still differs:

- ART decodes UTF-8 in `StringFactory.newStringFromUtf8Bytes`
  (`art/runtime/native/java_lang_StringFactory.cc`) with one U+FFFD per
  maximal subpart, as Rust's `from_utf8_lossy` does. JDK 25 replaces an
  encoded surrogate (`ED A0`..`ED BF` and a continuation byte) with one.
  4 cases.
- Android's `java.util.regex` is ICU, whose `\s` is `[\p{WhiteSpace}]`
  (`icu4c/source/i18n/regexst.cpp`); the JDK's is ASCII. 8 cases.
- A `URLDecodeException` message that cuts a surrogate pair in half holds a
  lone surrogate in Kotlin and U+FFFD in Rust. 1 case.
- Ktor's RFC 6265 date lexer never moves past a character above U+00FF, so
  such a date never returns; the port returns no date. 2 cases.

```sh
python3 -I parity/ktor-cookies/verify.py
```

`verify.py` checks the SHA-256 of each jar in the Gradle cache, compiles and
runs the oracle in a temporary directory and compares its output with the
committed cases byte for byte. `--update` rewrites them after a deliberate
change. Recorded run: OpenJDK 25.0.5.1.

Not covered: Android itself (the differences above were read from the ART and
ICU sources, not run on a device), WebView's `CookieManager`, and the storage
policy in `cookie/store.rs`, which ports the app's `EhCookieStore` and is
covered by its own tests.

## Repository root move (2026-12-13)

The cases file is now `crates/ehviewer-net/test_data/ktor_cookies.tsv` (was under `app/src/main/rust/crates/net`) and the verify command is `python3 -I parity/ktor-cookies/verify.py`. The generated header names the new path; all 313 cases are unchanged.
