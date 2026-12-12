# room-paging lane

Proves `ehviewer_storage::paging` against Room's own paging arithmetic.

`HistoryDao.joinListLazy` and `LocalFavoritesDao.joinListLazy` (with and without a
title) return room-paging 2.8.4 `LimitOffsetPagingSource`s. Their keys, `LIMIT`,
`OFFSET`, `prevKey`/`nextKey` and `itemsBefore`/`itemsAfter` come from
`androidx.room.paging.util.RoomPagingUtil`; refresh keys come from
`getClippedRefreshKey`.

## Reproduce

```sh
python3 -I native/parity/room-paging/verify.py          # check
python3 -I native/parity/room-paging/verify.py --write  # regenerate
```

The verifier checks the SHA-256 of each pinned artifact in the Gradle cache:
room-paging 2.8.4, paging-common 3.5.0, room-runtime 2.8.4, androidx.sqlite
2.6.2 (classpath only) and kotlin-stdlib 2.4.0. These are the versions the app
resolves. It takes `classes.jar` out of each AAR into a private temporary
directory and compiles `Oracle.java` with the pinned OpenJDK 25 under
`/usr/lib/jvm/java-25-openjdk-amd64`. There is no PATH fallback. The oracle runs
`RoomPagingUtil.queryDatabase` on 3,040 loads and `getClippedRefreshKey` on 210
anchors:

- A realistic grid: every load kind with the keys, load sizes (1, 10, 30) and
  counts (0–60) Room produces, against sources of count−1, count and count+3 rows.
- 1,000 seeded loads (seed 20261212) over the whole `Int` range, including
  negative keys, sizes and counts that Room never produces itself.

`convertRows` answers as SQLite would for a source of `total` rows: a negative
limit is unbounded and a negative offset is zero. The oracle also checks the
page SQL shape `SELECT * FROM ( <source> ) LIMIT <limit> OFFSET <offset>`.
`error` is the `IllegalArgumentException` that `LoadResult.Page` throws for a
negative `itemsBefore` (214 cases). Room's `load` turns it into
`LoadResult.Error`, and the port turns it into `paging::Error::NegativeItemsBefore`.

The committed fixture
`native/crates/ehviewer-storage/src/paging/cases.txt` is replayed by
`paging::tests::port_matches_room_paging_util`. That test runs the real wrapped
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
  ported. Copies are read-only; change notifications are a later C1 slice.
- No device run.
