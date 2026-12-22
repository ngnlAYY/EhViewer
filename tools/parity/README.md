# Parity lanes

Each lane compares part of the Rust application with the original Android
application (read from `ORIGINAL_COMMIT` through `tools/parity/tools/original.py`) or with
pinned JVM and AndroidX artifacts, and fails on any drift. Each lane's README
states what it proves and what it does not. Commands run from the repository
root; lanes that run Java need `JAVA_HOME` to name a JDK of `.java-version`'s
major version.

`inputs.json` names every third-party file the lanes read beyond the crate
registry: name, version, SHA-256 and source URL. `cargo xtask parity fetch`
downloads the absent ones (jars into the Gradle cache, ICU into
`build/parity-inputs`), and a lane refuses a file whose digest differs.

| Lane | Subject | Check |
| --- | --- | --- |
| `datastore-serializer` | DataStore 1.2.1 preference files | `cargo xtask parity datastore-serializer` |
| `jvm-utf8` | JVM decoding of malformed UTF-8 | `cargo xtask parity jvm-utf8` |
| `ktor-cookies` | Ktor 3.5.0 cookie codec | `cargo xtask parity ktor-cookies` |
| `database-schema` | Room schemas and DDL | `bash tools/parity/database-schema/verify.sh` |
| `room-delegate` | Room open delegates | `python3 -I tools/parity/room-delegate/export.py --check` |
| `room-migrations` | Room migration steps | `python3 -I tools/parity/room-migrations/export.py --check` |
| `room-paging` | Room paging 2.8.4 | `python3 -I tools/parity/room-paging/verify.py` |
| `icu-like` | SQLite ICU `LIKE` | `python3 -B tools/parity/icu-like/verify.py` |
| `java-regex` | `java.util.regex` outcomes for user-written expressions (host JDK, pinned ICU) | `python3 -B tools/parity/java-regex/verify.py` |

`python3 -B -m unittest discover -s tools/parity/tests` runs the tests of the
original-commit reader, the pinned-input reader and the java-regex corpus
encoding.
