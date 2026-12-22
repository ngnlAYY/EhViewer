# DataStore serializer oracle

Synthetic evidence that `ehviewer-preferences` reads, edits and writes
preference files exactly like the DataStore 1.2.1 the original ships.

`SerializerOracle.java` runs the pinned `PreferencesSerializer` and
`MutablePreferences` (classes from `datastore-preferences-core` and
`datastore-core` 1.2.1 AARs, with the pinned okio, protobuf-lite and Kotlin
jars) on the host JDK. Each case reads an input (or starts from an absent
file), applies `MutablePreferences` edits and records:

| Column | Content |
| --- | --- |
| `name` | Case name |
| `input` | Input bytes in hex; `-` for an absent file |
| `ops` | `set:<key hex>:<type>:<value>` / `remove:<key hex>:<type>`, `\|`-separated |
| `read` | `OK` or `CORRUPT:<exception>:<message>` |
| `entries` | `<key hex>:<type>:<value>` in iteration order |
| `reencoded` | `writeTo` of what was read |
| `equal` | Whether the edited preferences equal the read ones (DataStore then skips the write) |
| `written` | `writeTo` of the edited preferences, or `-` when equal |

Values: `BOOLEAN` 1/0, `INTEGER`/`LONG` decimal, `FLOAT`/`DOUBLE` raw bits in hex,
`STRING` UTF-8 hex, `STRING_SET` members' UTF-8 hex joined by `.`, `BYTES` hex.

Inputs: every `*.input.bin` in `inputs/` (as read and
after one edit), edit scenarios (insertion order, replacement, remove and re-add,
type changes, set order, NaN payloads and signed zeros, byte arrays, extremes,
40 keys, multi-byte lengths) and raw wire probes of the stream parser's
tolerances: truncation, unknown and stray groups, varint lengths, negative
lengths, invalid tags and wire types, strict keys against replacement-decoded
values, nested limits, messages that end at the end of input, and group nesting
limits. 183 cases.

`rust/crates/ehviewer-preferences/tests/preferences.rs` replays every case
against the Rust codec.

```sh
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 cargo xtask parity datastore-serializer
```

`cargo xtask parity datastore-serializer` checks the SHA-256 of each artifact in the Gradle cache
(`../inputs.json`; `cargo xtask parity fetch` downloads them) and of the
AARs' `classes.jar`, compiles and runs the oracle in a temporary directory and
compares its output with `cases.tsv` byte for byte. `--update` rewrites
`cases.tsv` after a deliberate oracle change.

`inputs/` also holds `invalid-utf8.jvm.bin` and `invalid-set.jvm.bin`, the
serializer's re-encoding of two inputs, which the `jvm-utf8` lane checks.

Not covered: Android's libcore (the host JDK decodes strings), coroutine
scheduling, multi-process coordination and the file I/O path, which the Rust
store tests cover against `DataStoreImpl`/`FileStorage` as read with `javap`.
