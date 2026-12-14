# Parity lanes

Each lane compares part of the Rust application with the original Android
application (read from `ORIGINAL_COMMIT` through `tools/original.py`) or with
pinned JVM and AndroidX artifacts, and fails on any drift. Each lane's README
states what it proves and what it does not. Commands run from the repository
root; lanes that run Java need `JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64`.

| Lane | Subject | Check |
| --- | --- | --- |
| `fixtures/signin`, `tools` | Source facts of the original sign-in screen | `python3 -B parity/tools/export_signin_baseline.py --output parity/fixtures/signin --check` |
| `secure-text` | Password masking and reveal rules | `bash parity/secure-text/check_host.sh --coverage` |
| `datastore-serializer` | DataStore 1.2.1 preference files | `python3 -I parity/datastore-serializer/verify.py` |
| `jvm-utf8` | JVM decoding of malformed UTF-8 | `python3 -B parity/jvm-utf8/verify.py` |
| `ktor-cookies` | Ktor 3.5.0 cookie codec | `python3 -I parity/ktor-cookies/verify.py` |
| `database-schema` | Room schemas and DDL | `bash parity/database-schema/verify.sh` |
| `room-delegate` | Room open delegates | `python3 -I parity/room-delegate/export.py --check` |
| `room-migrations` | Room migration steps | `python3 -I parity/room-migrations/export.py --check` |
| `room-paging` | Room paging 2.8.4 | `python3 -I parity/room-paging/verify.py` |
| `icu-like` | SQLite ICU `LIKE` | `python3 -B parity/icu-like/verify.py` |
| `java-regex` | `java.util.regex` outcomes for user-written expressions (host JDK and ICU) | `python3 -B parity/java-regex/verify.py` |
| `material3-colors` | Material 3 colors | `python3 -B parity/material3-colors/export.py --check` |
| `material3-tokens` | Material 3 typography, shapes and motion | `python3 -B parity/material3-tokens/export.py --check` |
| `material3-cam` | CAM16 behind the API 31 to 33 dynamic colors | `python3 -B parity/material3-cam/export.py --check` |
| `materialkolor` | Wallpaper color scheme of API 27 to 30 (HCT, tonal palettes, `dynamicColorScheme`) | `python3 -B parity/materialkolor/export.py --check` |

`python3 -B -m unittest discover -s parity/tests` runs the tests of the sign-in
exporter, the original-commit reader, the Material 3 color and token exporters,
the CAM16 driver, the materialkolor driver and the java-regex corpus encoding.

## Sign-in baseline

Source-based characterization, not renderer or device parity acceptance. It
freezes `SignInScreen.kt`, the resource qualifiers, labels, vector and license
and the theme references; the canonical source inventory carries byte sizes and
SHA-256 hashes. Kotlin sources the exporter does not know fail closed; review
the facts before updating a supported hash. Resource keys such as `app_waring`
keep the original spelling. `--check` never rewrites fixtures and exits nonzero
on drift or a missing artifact; without it, generation is intentional and
follows source review. `--repo` may name an already extracted tree. The commit
read is printed, never embedded into the fixtures.

The baseline contains:

- compact/medium versus expanded order, button ordering, resource widths and
  margins, modifier ordering and inline dp facts;
- 12 locales and 13 keys, with explicit missing and conflicting declarations
  and fallback candidates; raw XML text, escapes and format markers;
- the original vector and the GPL-3.0-or-later notice and license bytes;
- username-first exact-emptiness validation, sticky errors, password reveal
  mode, failure-dialog resources and cancellation behavior;
- theme defaults, dynamic and wallpaper branches and expressive motion references.

Android qualifier and locale resolution, Material 3 ripple, dynamic colors,
IME, autofill, accessibility, insets, password reveal timing, rasterization
and screenshots are separate gates. Matching labels do not mean a matching UI.
The exporter reads bounded repository XML and rejects DTD and entity
declarations; its tests mutate only temporary copies.
