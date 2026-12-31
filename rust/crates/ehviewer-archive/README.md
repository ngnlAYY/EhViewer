# ehviewer-archive

Archives without platform code: the application's CBZ writer and validator,
and bounded readers for the ZIP, 7z, RAR, TAR and compressed formats
galleries arrive in.

## Modules

- `writer`: deterministic, sequential CBZ writing; the crate root validates
  what it writes (`validate_generated_cbz`).
- `production_zip`: the full ZIP codec set, encryption and metadata. `rawzip`
  walks the central directory first, in a buffer of fixed size, so an archive
  over the limits is refused before `zip` makes an entry for each record. The exact
  pin of `rawzip` also fixes how far it searches for the end of the directory: an
  update reruns the record count, ZIP64 and CRC tests and the Android builds.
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
  RAR is read through a descriptor of its own, at a position of its own, so
  the file's position is neither used nor moved; its decoder runs on a scoped
  thread beside the copy into the writer. The parsed RAR and 7z headers stay
  with the open archive, and so do the keys a RAR password derives. A member of
  a RAR archive that is not solid is decoded alone. Where the archive or any of
  its members is solid, every member before the wanted one is decoded too,
  unless its image is kept (below). A member split over volumes fails its
  extraction. The history a solid RAR 5 or 7 stream carries from one member to
  the next is at most the smaller of the declared dictionary and the bytes
  decoded since the last member without the solid flag (a later smaller
  dictionary is not counted on to shrink it). A page, or the password check of
  an encrypted archive, that would take it over 256 MiB is refused before
  anything is decoded. A member without that flag and no larger than an image
  may carry as much as its own size. While a member of up to 512 MiB decodes,
  the decoder holds its packed data, its whole output, the history and, while
  filters are applied, a copy of the end of the output of up to the dictionary
  and of the block being filtered. The history's buffer may be a quarter larger
  than the declared dictionary, and a long solid stream fills it: 320 MiB for a
  history of 256 MiB. Older RAR formats have histories of fixed sizes and PPMd
  models of at most 256 MiB. The six standard RAR 3 filters run as native code;
  any other filter program runs in the decoder's sandbox, without I/O, under
  its instruction budget.
  7z decodes under the dictionary limits of ZIP, only the block that holds the
  member and only up to it; a member name that climbs out of its directory
  fails the 7z decode. 7z allows dictionaries of up to 256 MiB, PPMd models
  included, and decodes on one thread, so no decoder's dictionary or model is
  larger than that.
  The password check of an encrypted RAR or 7z archive decodes through the
  checksum of one encrypted member: the smallest of a RAR that is not solid,
  the members up to the first encrypted one of a solid RAR, and the start of
  one encrypted 7z block, on until checksums cover four bytes or the block
  ends. A RAR member under four bytes is checked only when every encrypted one
  is that short. A member under another password fails at its own extraction.
  A page late in a solid stream costs the decoding of the members before it, so
  `open_spooling` with a directory starts a thread, once the archive is
  readable, that decodes a solid RAR, or the 7z blocks of several members,
  forward once and keeps each image in an unlinked file there, of an encrypted
  archive too. A kept image is read at any time without decoding (`KeptImages`
  also reads it without the archive), an image not reached yet waits for the
  thread, and the 7z block of the image asked for last is decoded next. A
  member that cannot be decoded ends its block's pass, in RAR the whole pass:
  the images before it stay, and each of the others is extracted from the
  archive, which reports its failure. Nothing is kept, and every extraction
  decodes from the start of the stream, without the directory, when the images
  do not fit its free space (at most 4 GiB, 512 MiB stay free), when the RAR
  history limit refuses a member up to the last image, or when a 7z member name
  climbs out. Dropping the archive stops the thread at its next write, a RAR
  decoder also inside a member, without waiting for it.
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
and RAR uses `rars` without its parallel decoding. It takes no part in those
limits: the history bound above and the members' declared sizes are what bound
it.

## Evidence and gates

Format fixtures sit beside their tests and in `test_data/`; the RAR
fixtures there are adapted from libarchive's reference archives (see
`NOTICE.txt`). The encrypted fixtures carry the test-only passwords
`secret` and `password`.
