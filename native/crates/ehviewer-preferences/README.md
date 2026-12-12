# ehviewer-preferences

DataStore Preferences 1.2.1, as the application ships it: the file format as
`PreferencesSerializer` reads and writes it, and one file as `DataStoreImpl`
uses `FileStorage` in a single process. No application path discovery; the
application does not call it yet (C3 slice 2).

## Modules

| Public path | Source | Role |
| --- | --- | --- |
| `preferences` | `src/datastore/preferences.rs` | Ordered preferences, protobuf-lite stream decoding, insertion-order encoding, `MutablePreferences.equals` |
| `store` | `src/datastore/store.rs` | `PreferencesFile`: cached read, write-if-changed through `<file>.tmp`, `SharedPreferencesMigration` merge |
| `jvm_utf8` | `src/codec/jvm_utf8.rs` | Bounded pinned-JVM UTF-8 replacement decoder for string values and set members |

## Dependencies

None outside `std`.

## Evidence and gates

- [`native/parity/datastore-serializer`](../../parity/datastore-serializer/README.md):
  183 cases from the pinned serializer, replayed by `tests/preferences.rs`.
- `tests/store.rs` exercises the store on a real filesystem in per-test
  directories under the system temporary directory, including a failed scratch
  write and a failed rename.
- [`native/parity/jvm-utf8`](../../parity/jvm-utf8/README.md) for the decoder.
- `preferences.rs` and `store.rs` are owners in `scripts/check_native_coverage.py`
  (≥95% lines and functions each).

Kept bound: a string value or set member that is not UTF-8 and is longer than
one MiB before or after replacement is `LimitExceeded`; the JVM writes only
UTF-8, so its own files never contain one.
