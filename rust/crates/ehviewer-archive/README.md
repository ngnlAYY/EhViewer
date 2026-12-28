# ehviewer-archive

Archives without platform code: the application's CBZ writer and validator,
and bounded readers for the ZIP, 7z, RAR, TAR and compressed formats
galleries arrive in.

## Modules

- `writer`: deterministic, sequential CBZ writing; the crate root validates
  what it writes (`validate_generated_cbz`).
- `production_zip`: the full ZIP codec set, encryption and metadata.
- `production_tar`: TAR extended and sparse metadata and streamed members.
- `archive_filters`: bounded seekable views over nested gzip and XZ streams.
- `image_archive`: `ImageArchive`, the images of a ZIP, 7z, RAR (4 and 5)
  or TAR archive, plain or inside gzip and XZ streams, opened from a file by
  content. It indexes the regular members with an image extension, without the
  AppleDouble files macOS adds (below `__MACOSX`, or named `._*`). On request
  they sort by natural order over the name bytes the archive stores, so names
  that are not UTF-8 keep apart (symbolic and hard links, junctions and RAR 5
  file copies are not regular members, and a 7z symbolic link is told by its
  Unix file mode), reports whether a password is needed, checks passwords,
  lists names, extensions and sizes, and decodes a member into a buffer or a
  writer. Passwords are wiped on drop; a 7z password must be UTF-8. Members are
  at most 512 MiB and non-empty; RAR 5 members up to that size decode whole.
  RAR is read through `/proc/self/fd`, so the file must be an open Linux or
  Android file; its decoder runs on a scoped thread beside the copy into the
  writer. The parsed RAR and 7z headers stay with the open archive. A member
  of a RAR archive that is not solid is decoded alone; a solid one decodes
  every member up to it and stops there. The history a solid RAR 5 or 7 stream
  carries from one member to the next is at most the smaller of the declared
  dictionary and the bytes decoded since the last member without the solid flag
  (a later smaller dictionary is not counted on to shrink it). A page, or the
  password check of an encrypted archive, solid or not, that would take it over
  256 MiB is refused before anything is decoded; the password check decodes
  every member, so a compressed member over 512 MiB that declares a dictionary
  over 256 MiB refuses it. A member without that flag and no larger than an
  image may carry as much as its own size. While a member of up to 512 MiB
  decodes, the decoder also holds its packed data, its whole output (twice
  while filters are applied), a copy of the carried history, and a history
  buffer grown by that output, whose allocation it keeps. Older RAR formats
  have histories of fixed sizes and PPMd models of at most 256 MiB.
  7z decodes under the dictionary limits of ZIP, only the block that holds the
  member and only up to it, so a late member of a solid block costs the earlier
  ones' decoding; a member name that climbs out of its directory fails the 7z
  decode. 7z allows dictionaries of up to 256 MiB, PPMd models included, and
  decodes on one thread, so no decoder's dictionary or model is larger than
  that.
  A gzip or XZ container can only be read forward. `open_spooling` keeps its
  decoded stream in an unlinked file of at most 4 GiB in the given directory,
  so members are read at any position and nothing is left behind, also after a
  crash. Without the directory, or when the stream does not fit, a later
  member is decoded from where the last one ended and an earlier one from the
  start; the decompression work limit counts for each extraction alone.
- `update_package`: update ZIP selection and extraction, apart from comics;
  `extract_apk_to_file` extracts into a distinct, emptied regular file and
  empties it again on failure. `package_name` reads the application id an APK
  declares: the `package` attribute of the root element of its compiled
  `AndroidManifest.xml` (UTF-8 or UTF-16 string pool, manifest at most
  8 MiB, every length and index checked).

The ZIP, XZ and 7z decoders' allocations are bounded through
`ehviewer-codec-limits`; the zip, lzma-rust2 and sevenz-rust2 crates are
patched in `vendor/` for that. 7z uses `sevenz-rust2` (AES-256, bzip2, PPMd)
and RAR uses `rars`, which decodes outside those limits.

## Evidence and gates

Format fixtures sit beside their tests and in `test_data/`; the RAR
fixtures there are adapted from libarchive's reference archives (see
`NOTICE.txt`). The encrypted fixtures carry the test-only passwords
`secret` and `password`.
