# Parity lanes

Each lane compares part of the Rust application with the original Android
application (read from `ORIGINAL_COMMIT` through `tools/parity/tools/original.py`) or with
pinned JVM and AndroidX artifacts, and fails on any drift. Each lane's README
states what it proves and what it does not. Commands run from the repository
root; lanes that run Java need `JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64`.

| Lane | Subject | Check |
| --- | --- | --- |
| `fixtures/signin`, `tools` | Source facts of the original sign-in screen | `python3 -B tools/parity/tools/export_signin_baseline.py --output tools/parity/fixtures/signin --check` |
| `secure-text` | Password masking and reveal rules | `cargo xtask parity secure-text --coverage` |
| `datastore-serializer` | DataStore 1.2.1 preference files | `cargo xtask parity datastore-serializer` |
| `jvm-utf8` | JVM decoding of malformed UTF-8 | `cargo xtask parity jvm-utf8` |
| `ktor-cookies` | Ktor 3.5.0 cookie codec | `cargo xtask parity ktor-cookies` |
| `database-schema` | Room schemas and DDL | `bash tools/parity/database-schema/verify.sh` |
| `room-delegate` | Room open delegates | `python3 -I tools/parity/room-delegate/export.py --check` |
| `room-migrations` | Room migration steps | `python3 -I tools/parity/room-migrations/export.py --check` |
| `room-paging` | Room paging 2.8.4 | `python3 -I tools/parity/room-paging/verify.py` |
| `icu-like` | SQLite ICU `LIKE` | `python3 -B tools/parity/icu-like/verify.py` |
| `java-regex` | `java.util.regex` outcomes for user-written expressions (host JDK and ICU) | `python3 -B tools/parity/java-regex/verify.py` |

`python3 -B -m unittest discover -s tools/parity/tests` runs the tests of the sign-in
exporter, the original-commit reader and the java-regex corpus encoding.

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
