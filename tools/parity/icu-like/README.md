# ICU LIKE lane

Android's platform `SQLite` is built with `-DSQLITE_ENABLE_ICU` (AOSP
`external/sqlite/dist/Android.bp`, device target), so `LIKE` on every
connection is `icuLikeFunc`: Unicode simple case folding instead of
`SQLite`'s ASCII-only built-in. Room queries that depend on it:
`SearchDao.rawSuggestions`, `DownloadLabelDao.search` and the `thumb` prefix
rewrite in `DatabaseMigrations.kt`. `ehviewer-storage` registers a Rust port
(`src/icu_like`) on every connection it opens.

```sh
cargo xtask parity fetch                             # once: the pinned ICU
python3 -B tools/parity/icu-like/verify.py           # check
python3 -B tools/parity/icu-like/verify.py --write   # regenerate cases after review
```

`verify.py` is offline and fails closed:

1. `export_folding.py` output (`src/icu_like/folding.rs`) is current for the
   committed `CaseFolding-16.0.0.txt` (SHA-256 `6f1f9c58…09bb`, byte-identical
   to https://www.unicode.org/Public/16.0.0/ucd/CaseFolding.txt). Statuses C and
   S only. The file is Unicode's, under the
   [Unicode License](https://www.unicode.org/license.txt).
2. The table equals the pinned ICU 76's `u_foldCase_76(c, U_FOLD_CASE_DEFAULT)` for all
   1,114,112 code points and five out-of-range values (loaded with `ctypes`).
3. `icuLikeCompare` with `icuUtf8Trans1`, `SQLITE_ICU_READ_UTF8` and
   `SQLITE_ICU_SKIP_UTF8` is extracted verbatim from the bundled `SQLite` 3.55.0
   amalgamation (`libsqlite3-sys` 0.41.0, SHA-256 `d16663a4…df5a`), compiled
   against ICU 76, and run on 10 handpicked quirks plus 1,500 seeded cases (half
   derived from their patterns; 555 match). The output is
   `src/icu_like/cases.txt`; the Rust unit test replays every case.

Not covered: devices run their own `SQLite`/ICU versions (API 23 ships an older
`icu.c` that decodes with `U8_NEXT_UNSAFE` and an older Unicode version), so
behavior is identical for well-formed UTF-8 and current Unicode data, not for
every malformed byte sequence or newly encoded character. REAL operands and
ill-formed `ESCAPE` strings fail closed instead of being formatted or turned
into `U_SENTINEL`.
