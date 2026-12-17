# ADR 0001: Stream ZIP metadata with rawzip

- Status: Accepted

## Context

The ZIP/CBZ reader rejects archives with more than 100,000 central-directory
entries before it allocates metadata proportional to the declared count. The
`zip` reader builds its complete entry vector before the caller can inspect
its length, so a check after construction bounds behaviour but not allocation.

The reader must also handle ZIP64, Stored and Deflate extraction, CRC
verification, natural ordering and the source descriptor offset. A second
application-owned EOCD/ZIP64 parser would duplicate security-sensitive format
logic.

## Decision

Indexing and central-directory preflight in `ehviewer_archive::production_zip` (used by
`ehviewer_archive::image_archive`) use the exactly pinned `rawzip` crate. The generated-CBZ
writer, the generated-CBZ validator and the test fixture builder use `zip`, whose eager
representation is safe for data the application produces itself.

1. Locate the classic EOCD or ZIP64 record through
   `rawzip::ZipArchive::from_seekable` with a fixed record buffer
   (`MAX_CENTRAL_DIRECTORY_RECORD_SIZE`, about 192 KiB).
2. Reject an `entries_hint()` above 100,000 before iterating the directory.
3. Stream records without reserving from the declared count, apply the same
   limit to the observed count, and require observed and declared counts to
   match.
4. Keep metadata only for playable entries: raw name bytes, a wayfinder,
   compression, extension and bounded uncompressed size.
5. Reopen a bounded archive view for extraction, decode only Stored or Deflate,
   and read through `rawzip`'s CRC and size verifier before reporting success.

The exact pin also fixes the bounded EOCD search of the dependency. Upgrading
it requires rerunning the count-mismatch, ZIP64, CRC and coverage tests and the
Android target builds before the lockfile changes.

## Consequences

- Metadata is processed with a constant record buffer plus the bounded index of
  playable entries.
- Classic and ZIP64 declarations are checked against the records streamed.
- The archive crate carries both `rawzip` (reading) and `zip` (writing and
  validation), each with its documented role.
- File names stay byte strings during filtering and sorting, so invalid UTF-8
  needs no lossy conversion.
- Encrypted ZIP, unsupported compression, RAR, 7z and tar are handled by
  `production_zip` (`zip` fallback) and `image_archive`, outside `rawzip`.
