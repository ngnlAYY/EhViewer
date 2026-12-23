# room-paging lane

Proves `ehviewer_storage::paging` against Room's own paging arithmetic.

In the original application, `HistoryDao.joinListLazy` and
`LocalFavoritesDao.joinListLazy` (with and without a title) return room-paging
2.8.4 `LimitOffsetPagingSource`s. Their keys, `LIMIT`, `OFFSET`,
`prevKey`/`nextKey` and `itemsBefore`/`itemsAfter` come from
`androidx.room.paging.util.RoomPagingUtil`.

## Reproduce

```sh
python3 -I tools/parity/room-paging/verify.py          # check
python3 -I tools/parity/room-paging/verify.py --write  # regenerate
```

The verifier checks the SHA-256 of each artifact in the Gradle cache against
`../inputs.json` (`cargo xtask parity fetch` downloads them):
room-paging 2.8.4, paging-common 3.5.0, room-runtime 2.8.4, androidx.sqlite
2.6.2 (classpath only) and kotlin-stdlib 2.4.0. These are the versions the
original application resolves. It takes `classes.jar` out of each AAR into a
private temporary directory and compiles `Oracle.java` with the JDK under
`JAVA_HOME` (or the one on the `PATH`). The oracle runs
`RoomPagingUtil.queryDatabase` on 2,054 refresh and append loads (the
application never prepends):

- A realistic grid: both load kinds with the keys, load sizes (1, 10, 30) and
  counts (0–60) Room produces, against sources of count−1, count and count+3 rows.
- 1,000 seeded loads before the prepend ones are dropped (seed 20261212) over the whole `Int` range, including
  negative keys, sizes and counts that Room never produces itself.

`convertRows` answers as SQLite would for a source of `total` rows: a negative
limit is unbounded and a negative offset is zero. The oracle also checks the
page SQL shape `SELECT * FROM ( <source> ) LIMIT <limit> OFFSET <offset>`.
`error` is the `IllegalArgumentException` that `LoadResult.Page` throws for a
negative `itemsBefore` (191 cases). Room's `load` turns it into
`LoadResult.Error`, and the port turns it into `paging::Error::NegativeItemsBefore`.

The committed fixture
`rust/crates/ehviewer-storage/src/paging/cases.txt` is replayed by
`paging::tests::windows_and_counts_match_the_room_paging_lane`. That test runs the real wrapped
SQL on an in-memory SQLite table, so the oracle's simulated rows and SQLite's
`LIMIT`/`OFFSET` must agree as well.

## Limits

- This is the host JVM (OpenJDK 25), not ART. The code under test is plain
  `Int` arithmetic and does not depend on the platform.
- The count query (`SELECT COUNT(*) FROM ( <source> )`, read with `getInt`) and
  the `CommonLimitOffsetImpl` split (count and first page in one DEFERRED
  transaction; later loads reuse the count) come from javap evidence. Integration
  tests on Room-shaped copies cover them; the oracle does not run them.
- `LoadResult.Invalid` after an `InvalidationTracker` notification is not
  ported.
- No device run.
