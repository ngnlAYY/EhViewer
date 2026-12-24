# ehviewer-spider

The spider: the per-gallery page fetcher the reader and the downloads share.
A `Queen` serves one gallery: it resolves page tokens, asks the site for each
page's image, downloads it and stores it in the gallery's download directory or
in the read cache. Depends on `ehviewer-domain`, `ehviewer-net`,
`ehviewer-http`, `ehviewer-engine`, `ehviewer-i18n` and `ehviewer-locks`.

## Modules

- `config`: `Config` (site, workers, delay, speed level, original images,
  timing), `Source` (a reader of the settings as stored now) and `Services`
  (engine, download library, caches).
- `gallery`: `Gallery`, the list summary and optional detail tags of a gallery.
- `event`: `Event`, the typed progress values, and `Mode`.
- `error`: `Error` and `Fatal`.
- `storage`: the `Directory` (also opening files for reading and seeking, as
  `ReadSeek`, and handing out the plain file of a host directory), `BlobCache` and `Downloads` traits, the host
  `HostDirectory`, `HostDownloads` and the bounded `DiskCache`.
- `queen`: `Queen`, the page queue, workers and page states.
- `registry`: `Registry`, one queen per gallery with read and download
  references; `Registry::new` reads a `Source` for each new queen; `Registry::release` takes the `save_as_cbz` setting and reports whether the last reference ended and
  the queen stopped. `Registry::clear_cache` removes a gallery's pages from the
  read cache without a queen.
- Private: `info` (the metadata file and token map), `den` (where pages
  live), `comic` (`ComicInfo.xml`).

## Behaviour

- A queen (`Queen::new`, or one a `Registry` makes) takes
  the worker limit, the delay, the multi-page viewer flag and the clocks from
  its source when it is created; the original-image switch is read for every
  page job, the speed level for every transfer and the site for every request.

- A queen takes the page count from the metadata file (or info cache), else from
  the first preview page. When the gallery it is given declares another count
  than the metadata holds, it reads the first preview page: the count the site
  gives there wins, its tokens replace the stored ones for those pages and the
  other stored tokens stay. When that read fails, the declared count stands with
  the stored tokens and is written back, and a page without a token is looked up
  when it is requested. Stored page files are kept.
- Pages run on at most `Config::threads` workers; a request waits for a worker
  in the order it was made. Token resolution and the pause of
  `Config::delay` between site requests are serialised in that order.
- A request fetches a failed page again, and a stored page when it forces.
  This holds in download mode too, where any other request waits for the job
  the page has: a gallery ends when every page is stored or failed, so a page
  that is reset needs a job. Such a fetch asks the site like any other and can
  spend image quota.
- A page token comes from the metadata file, the multi-page viewer (when
  available) or the preview page that lists it, tried twice; the file is read
  from the download directory, else the info cache, and is written back when
  the queen stops. A stopping download queen with `save_as_cbz` whose
  directory holds `<gid>.cbz` writes neither `ComicInfo.xml` nor the file.
- The image location comes from the reader page (HTML, or the API once a show
  key is known); the original image is requested when asked for and offered.
  A failed attempt retries up to twice with the transitions of
  `ehviewer_domain::reader::fetch`.
- A transfer fails when no response head arrives within `Timing::connect` or the
  rolling speed falls below the configured level (`ehviewer_http::pace`).
- Pages go to the download directory (through a `.tmp` file, written in
  blocks of 256 KiB) when the gallery has one, else to the read cache while the
  queen is in read mode. A page stored in the directory replaces the page's
  files of other extensions, so it has one; a file that cannot be deleted is
  logged and stays. It also drops the page's read-cache entry, which would be
  read ahead of the file. The caches read and write the contents of their files
  outside the lock of their index, each write through a scratch file of its
  own; the order of use outlives the process through the files' modification
  times. A read mode
  queen that receives a download reference copies cached pages into the
  directory instead of fetching them again.
- A failed page reports a `PageError`: its text in the base locale and, for
  the page token error, the timeouts, the quota, the funds and the engine's
  Cloudflare, IP ban and parse errors, the `ehviewer-i18n` key a renderer
  localizes it by. `Fatal::key` does the same for the failures the user must
  act on.
- Progress is `Event` values on channels from `Queen::subscribe`; the crate
  holds no global state.
- `ehviewer-download` makes the CBZ archives. `ehviewer-android` implements
  `Directory` and `Downloads` over the Storage Access Framework and plain
  paths, with the directory name and artist records in the database.

## Checks

Tests run the queen against loopback servers (`Config::routes` sends the site's
hosts to them) and temporary directories.
