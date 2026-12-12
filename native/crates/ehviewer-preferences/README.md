# ehviewer-preferences

DataStore Preferences 1.2.1 compatible storage, verified only on synthetic host
fixtures. No application path discovery and no product consumer.

## Modules

| Public path | Source | Role |
| --- | --- | --- |
| `preferences` | `src/datastore/preferences.rs` | Codec and synchronous host file runtime |
| `preference_lock` | `src/datastore/preference_lock.rs` | Linux/Android directory lock and temporary file ownership (rustix) |
| `jvm_utf8` | `src/codec/jvm_utf8.rs` | Bounded pinned-JVM UTF-8 replacement decoder |

`lib.rs` re-exports the three modules at the crate root, so in-crate paths such
as `crate::preferences` stay valid. The codec region of `preferences.rs` is
hash-bound by the preference-lock baseline: do not reformat or move it.

## Dependencies

`rustix` `=1.1.5` (fs, std) on Linux and Android only.

## Evidence and gates

- `native/parity/preferences/`, `native/parity/preference-lock/`
  (`verify.py`, which also runs the preferences owner gate) and
  `native/parity/jvm-utf8/`. Each enforces an independent ≥95% owner gate.
- Tests create scratch roots `fixtures/` and `kernel-fixtures/` in this crate
  directory (ignored by git); they never open production data.
- `src/datastore/preferences.rs` is a recorded layout-baseline exception (680
  production lines). Splitting it requires rebinding the codec byte-region proof.

Android locking, malformed-value parity, settings migration/UI and device
durability remain pending.
