# Test and coverage policy

The policy for the Rust application. The test policy of the in-app migration
(Kotlin unit, screenshot and device tests over JNI) is in
[history/kotlin-shell-testing.md](history/kotlin-shell-testing.md).

## Coverage

Every owner, one module or file that owns a rule, has its own gate: at least
95% line coverage and 95% function coverage of that file, measured by
`cargo llvm-cov` on the tests that target it. A crate or workspace average
never compensates for an under-tested owner.

- `scripts/check_{p1,p2,p3,p4,p5,followup,cookie,http,preview_token,screen,updater}_coverage.py`
  list the core owners (`crates/eh_*`); each script measures its owners one by
  one. `scripts/tests/test_coverage_owners.py` checks that every owner exists,
  sits in its package and appears in one gate only.
- `scripts/check_native_coverage.py` checks the application owners
  (`crates/ehviewer-*`) against one workspace report.
- Lanes with std-only harnesses (secure-text, jvm-utf8, database-schema)
  measure their owners themselves.

A new owner adds itself to one gate in the commit that adds it.

## Test layers

1. Unit tests beside each module (`<module>/tests.rs` or a `tests` module):
   offline, deterministic and parallel-safe. They carry the coverage proof.
2. Integration tests in `crates/<name>/tests/`, importing the crate by name.
3. Wire tables and golden fixtures (`test_data/`, `crates/*/test_data/`): the
   recorded answers of the original application (screen requests, CBOR
   envelopes, parsed pages). A changed answer is a behaviour change and is
   recorded as one.
4. Parity lanes (`parity/`): oracles built from the original application at
   `ORIGINAL_COMMIT` or from its pinned libraries (Room, DataStore, Ktor, the
   JDK). They bind their sources by hash; moving a bound source rebinds its lane
   in the same commit.
5. UI and device evidence: pixel and interaction comparison with the original
   screenshots (Roborazzi baselines at `ORIGINAL_COMMIT`) and device runs. A
   device run needs fresh permission per slice; compiling or packaging an APK
   is not device evidence.

Tests never reach the network. Scratch files stay in the crate's ignored
`fixtures/` directories or a temporary directory.

## Before every commit

Run every check in the README's "Checks" section: format, layout and naming,
Python gate tests, Clippy (host and the three Android ABIs), rustdoc, every
parity lane and every coverage gate. Run the unit tests (`cargo test
--workspace` and the Python tests) twice, the second time uncached. Record
any gate that was not run, and failed attempts, in the progress log.
