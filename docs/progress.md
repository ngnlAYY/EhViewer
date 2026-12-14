# Progress

One entry per commit, newest last.

- `abc3476a8`: the repository became the Rust workspace; the original
  application is read from `11c2e80c3`.
- `48a96459a`: Material 3 colors of the original theme (`ehviewer-theme`).
- `066ce05bd`: every crate is named `ehviewer-*`; one coverage gate covers all
  owners.
- Typed refactor: `ehviewer-domain` and `ehviewer-net` expose plain typed Rust,
  with no envelopes, versions, message encodings, UTF-16 slices or op-code
  dispatchers. Every rule stays, including the download metadata file codec,
  transfer speed, preview paging, reader navigation and the comment, entry and
  favourite decisions. Retired lanes and history documents are deleted;
  comments and documents describe only the current application.
  `scripts/check_coverage.py` checks every production source with code (170
  files at 95% or more); 914 tests. A first pass deleted eleven rule modules as
  unused; they were restored as typed modules. Not run: CI, the x86_64 and
  armeabi-v7a APKs, device runs.
