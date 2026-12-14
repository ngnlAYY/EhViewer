# ehviewer-preferences

DataStore Preferences 1.2.1, as the application ships it: the file format as
`PreferencesSerializer` reads and writes it, and one file as `DataStoreImpl`
uses `FileStorage` and `SingleProcessCoordinator`. No application path
discovery. From C3 slice 2 the original application's `Settings` and
`Remembered` stores used it through `eh_ffi` (`jvm/preferences.rs`), with
Kotlin keeping `DataStoreImpl`'s locks, state and data flow, until ADR 0012
removed that application from the repository.

## Modules

| Public path | Source | Role |
| --- | --- | --- |
| `preferences` | `src/datastore/preferences.rs` | Ordered preferences, protobuf-lite stream decoding, insertion-order encoding, `MutablePreferences.equals` |
| `store` | `src/datastore/store.rs` | `PreferencesFile`: uncached `read` before a write, cached `data`, write-if-changed `update` through `<file>.tmp`, `initialize` with the `SharedPreferencesMigration` merge, the coordinator's version |
| (private) | `src/datastore/wire.rs` | protobuf-lite's stream reader and the writer's encoding |
| `jvm_utf8` | `src/codec/jvm_utf8.rs` | Bounded pinned-JVM UTF-8 replacement decoder for string values and set members |

## Dependencies

None outside `std`.

## Evidence and gates

- [`parity/datastore-serializer`](../../parity/datastore-serializer/README.md):
  183 cases from the pinned serializer, replayed by `tests/preferences.rs`.
- `tests/store.rs` exercises the store on a real filesystem in per-test
  directories under the system temporary directory, including updates that
  start from the file rather than the cache, a failed scratch write, a failed
  rename and a failed initialization write.
- [`parity/jvm-utf8`](../../parity/jvm-utf8/README.md) for the decoder.
- `preferences.rs`, `wire.rs` and `store.rs` are owners in `scripts/check_native_coverage.py`
  (≥95% lines and functions each).

Kept bound: a string value or set member that is not UTF-8 and is longer than
one MiB before or after replacement is `LimitExceeded`; the JVM writes only
UTF-8, so its own files never contain one.
