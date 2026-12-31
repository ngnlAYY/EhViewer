# ehviewer-download

The download manager. It owns the download list and its labels, runs one
download at a time through the page fetcher, archives finished galleries as CBZ
and exports them. Notifications and the service lifetime are data a platform
adapter renders; the crate makes no platform call. Depends on
`ehviewer-domain`, `ehviewer-net`, `ehviewer-engine`, `ehviewer-storage`,
`ehviewer-preferences`, `ehviewer-spider` and `ehviewer-archive`.

## Modules

- `library`: `Library`, the list in memory and in the database: items,
  labels (add, rename, delete, move, change), ordering, filtering, removal,
  metadata read from the stored files, the start-up restore and the
  `location` it stores in, and `set_thumbnail_key`, which stores a download's
  thumbnail key, and `export_database` and `import_database`, which copy the
  database out and merge a backup copy in (what an import adds joins the
  lists). It reads the settings through a shared
  `SharedPreferences` handle. It implements
  the spider's `Downloads` trait.
- `queue`: `Manager` (its `SiteSource` is read when an archive is written) and `Pacing`. Commands: `start_download`,
  `start_range`, `start_all`, `stop_download`, `stop_range`, `stop_all`,
  `delete_download`, `delete_range`, and `delete_download_if`, which removes
  one download only while a condition still holds once it has stopped.
- `update`: `StoredVersions`, the stored pages of the downloads of earlier
  versions (page files, else the archive by page number) found by page token,
  and the pages whose tokens are not known (`untokened`, `learn`); `compare`,
  the judgement of how many pages of a newer version those pages cover.
  `Library::earlier_downloads` names the listed downloads that are earlier
  versions of a gallery.
- `item`: `Item`, one download with its state and progress.
- `event`: `Event`, the listener events as one typed stream
  (`Library::subscribe`).
- `archive`: `archive`, `post_archive`, `export_as_cbz`, `find_archive`.
- `settings`, `sort_mode`: the download settings read from the
  preferences file (worker limit, request delay, original images, CBZ,
  timeout speed level, title language) and the stored list modes.
- `location`: `Location`, where download directories live (`root` is its
  directory, when it exists), and `HostLocation` over `std::fs`.
- `notification`: `Notifier` turns events into notification operations
  (title, text, progress, actions, slots) and the summary of ended downloads.
- `service`: `Service` runs the commands a service receives and answers
  whether the process must stay alive (`Keep`). The Android adapter in
  [`ehviewer-android`](../ehviewer-android/README.md) (`service`) renders its
  notification operations and runs the foreground service.

## Behaviour

- A download is `None`, `Waiting`, `Downloading`, `Finished` or `Failed`;
  the transitions come from `ehviewer_domain::download`. One download runs at
  a time and the others wait in the order they were started. The worker limit
  of the fetcher comes from the settings.
- Each state change is stored in the database and reported as an `Event`.
  Volatile states found at start-up are reset to `None`.
- A download takes pages from the listed downloads among the earlier versions
  of its gallery, nearest first, which the source given to
  `Library::set_earlier_versions` names; tokens come from `.ehviewer`, else
  from the info cache. Those downloads are only read.
- `compare` answers `ehviewer_domain::gallery_versions::Reuse`. It uses the
  stored tokens and those the caller has first, then asks the site for missing
  ones, one document at a time, each with a turn of the caller's `Pace`; the
  earlier version's missing tokens come from its own preview pages. With
  original images wanted only originals count. A failed request, and tokens the
  site does not list while no page in common is known, are errors. Dropping the
  future stops it.
- Before a download directory is removed, the queen of its gallery lets go of
  it, so an open reader goes on; until the removal ends, a lookup that does not
  create the directory finds none.
- A download runs in download mode of the `Registry`. A finished gallery with
  `save_as_cbz` is archived first: the archive is written beside its name,
  validated, flushed to the device where the directory offers a plain file that
  can be flushed, then renamed to `<gid>.cbz`; an attempt that fails is made
  once more, since a page fetched again meanwhile can be replaced under it; the
  page files and `.ehviewer` are deleted once the fetcher is released. A stop
  does not cancel an archive that is being written: a start, removal or deletion
  of the same download waits for it, and the release then deletes those files.
  `ComicInfo.xml` follows the metadata policy, and an archived gallery is not
  rewritten.
- An archived gallery that is started again finishes without a request while its
  archive holds the download's page count. With `save_as_cbz`, the page files and
  `.ehviewer` left beside the archive are deleted, after the readers that share
  its fetcher have let go.
- A download's page count is the one it was last asked for: `start_download` of
  a listed gallery stores the count it is given (when above zero) and queues it,
  `start_range` and `start_all` leave it, and so do history and local favorite
  writes once it is known (above zero). A run takes the count its fetcher
  resolves. The metadata refresh takes it from `ComicInfo.xml` for a download
  that lacks pages or tags, and from `.ehviewer` for one that lacks pages and
  has no `ComicInfo.xml`.
- A run whose count differs from its archive's unpacks the archived pages below
  the count and archives again, whatever the setting says. It keeps the page
  files it has, by index, and the fetcher gets the rest. A run that ends with
  every page stored deletes the files past the count; a stopped or failed one
  keeps them, and the old archive.
- The import of existing directories takes a download's page count from its
  directory, and from a stored gallery row only when the directory has none. A
  backup import gives a new download the backup's count.
- A backup import gives a listed download without a label and without a history
  entry the label, time and artists of an earlier backup row
  (`ehviewer-storage`, "Backup import"), so importing the directories first and
  the database second keeps the label and the place in the list.
- A stopped download releases its page fetcher in the background: it reports
  an `Event::Changed` once the fetcher has written its files, and a start,
  removal or deletion of the same download waits for that release.
- The writes of a download keep the favorite stored with its gallery;
  `Library::set_favorite_slot` follows a change made elsewhere.
- A fatal fetcher failure (banned address, exhausted quota, insufficient funds)
  is an `Event::Fatal` and stops every download.
- `Service::on_event` and `Service::handle` return the notification
  operations and `Keep::Hold` while a download runs or waits or a stopped
  fetcher is still being released, else
  `Keep::Release`; the adapter stops the service on `Release`.

## Checks

Tests use temporary databases and directories and loopback servers for the
site and the image hosts.
