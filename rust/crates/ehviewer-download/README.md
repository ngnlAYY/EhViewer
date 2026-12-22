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
  `delete_download`, `delete_range`.
- `item`: `Item`, one download with its state and progress.
- `event`: `Event`, the listener events as one typed stream
  (`Library::subscribe`).
- `archive`: `archive`, `post_archive`, `export_as_cbz`, `find_archive`.
- `settings`, `sort_mode`, `filter_mode`: the download settings read from the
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
- `clock`: `Clock` and `SystemClock`.

## Behaviour

- A download is `None`, `Waiting`, `Downloading`, `Finished` or `Failed`;
  the transitions come from `ehviewer_domain::download`. One download runs at
  a time and the others wait in the order they were started. The worker limit
  of the fetcher comes from the settings.
- Each state change is stored in the database and reported as an `Event`.
  Volatile states found at start-up are reset to `None`.
- A download runs in download mode of the `Registry`. A finished gallery with
  `save_as_cbz` is archived first: the archive is written beside its name,
  validated, then renamed to `<gid>.cbz`; the page files and `.ehviewer` are
  deleted once the fetcher is released. `ComicInfo.xml` follows the metadata
  policy, and an archived gallery is not rewritten.
- An archived gallery that is started again finishes without a request.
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
site and the image hosts. The coverage gate requires 95% line and function
coverage per source file.
