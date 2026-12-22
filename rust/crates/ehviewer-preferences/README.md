# ehviewer-preferences

DataStore Preferences 1.2.1: the file format as `PreferencesSerializer` reads and
writes it, and one file as `DataStoreImpl` uses `FileStorage` and
`SingleProcessCoordinator`. No application path discovery.

## Modules

| Public path | Source | Role |
| --- | --- | --- |
| `preferences` | `src/datastore/preferences.rs` | Ordered preferences, protobuf-lite stream decoding, insertion-order encoding, `MutablePreferences.equals` |
| `store` | `src/datastore/store.rs` | `PreferencesFile`: uncached `read` before a write, cached `data`, write-if-changed `update` through `<file>.tmp`, `initialize` merging imported entries, the coordinator's version |
| `shared` | `src/datastore/shared.rs` | `SharedPreferences`: one file cloned into every part of the application, with `with` (borrows the content) and write-if-changed `change`. A `deferred` handle answers from memory and writes on a thread of its own; `commit` and `flush` wait for the disk |
| (private) | `src/datastore/wire.rs` | protobuf-lite's stream reader and the writer's encoding |
| `jvm_utf8` | `src/codec/jvm_utf8.rs` | Bounded pinned-JVM UTF-8 replacement decoder for string values and set members |

## Dependencies

`ehviewer-locks` and `log` (failed background writes).

## Evidence and gates

- [`tools/parity/datastore-serializer`](../../../tools/parity/datastore-serializer/README.md):
  183 cases from the pinned serializer, replayed by `tests/preferences.rs`.
- `tests/shared.rs` shows clones of one handle seeing each other's writes at once
  and what a deferred handle keeps in memory and on disk.
- `tests/store.rs` exercises the store on a real filesystem in per-test
  directories under the system temporary directory, including updates that
  start from the file rather than the cache, a failed scratch write, a failed
  rename and a failed initialization write.
- [`tools/parity/jvm-utf8`](../../../tools/parity/jvm-utf8/README.md) for the decoder.
- `cargo xtask coverage` holds every source file with code at 95% lines and
  functions or more.

Kept bound: a string value or set member that is not UTF-8 and is longer than
one MiB before or after replacement is `LimitExceeded`; the JVM writes only
UTF-8, so its own files never contain one.
