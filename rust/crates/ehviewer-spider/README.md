# ehviewer-spider

The spider: the per-gallery page fetcher the reader and the downloads share.
A `Queen` serves one gallery: it resolves page tokens, asks the site for each
page's image, downloads it and stores it in the gallery's download directory or
in the read cache. A download copies the pages that earlier versions of the
gallery have stored instead of fetching them. Depends on `ehviewer-domain`, `ehviewer-net`,
`ehviewer-http`, `ehviewer-engine`, `ehviewer-i18n` and `ehviewer-locks`.

## Modules

- `config`: `Config` (site, workers, delay, speed level, original images,
  timing), `Source` (a reader of the settings as stored now) and `Services`
  (engine, download library, caches).
- `gallery`: `Gallery`, the list summary and optional detail tags of a gallery.
- `event`: `Event`, the typed progress values, and `Mode`.
- `error`: `Error` and `Fatal`.
- `page_tokens`: `GalleryTokens`, the token map of one gallery for a reader
  other than the queen (`Registry::gallery_tokens`): what is stored first, then
  one document at a time (`next` names it, `read` requests it): the multi-page
  viewer when the account has it, else the preview page of a missing token.
  Every document goes into the info cache, merged with what is there. A preview
  page that brings no new token ends the reading.
- `stored_tokens`: the page tokens of a gallery that are stored in its metadata
  file or the info cache.
- `storage`: the `Directory` (also opening files for reading and seeking, as
  `ReadSeek`, and handing out the plain file of a host directory), `BlobCache` and `Downloads` traits, the host
  `HostDirectory`, `HostDownloads` and the bounded `DiskCache`; `StoredPages`,
  the pages of earlier versions that `Downloads::earlier_pages` hands out, with
  `copy_stored_page` and `holds_page`.
- `queen`: `Queen`, the page queue, workers and page states.
- `registry`: `Registry`, one queen per gallery with read and download
  references; `Registry::new` reads a `Source` for each new queen; `Registry::release` takes the `save_as_cbz` setting and reports whether the last reference ended and
  the queen stopped. `Registry::clear_cache` removes a gallery's pages from the
  read cache without a queen; `Registry::let_go_of_directory` is called before a
  download directory is removed.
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
- A queen that could read no metadata at all has no page token. The next page
  job that needs one reads the first preview page again; the page count stays.
  A failed read stands for every job launched before it, so a download makes
  one request while the site cannot be read, and a later request or retry
  reads again.
- Pages run on at most `Config::threads` workers, and every page job queues for
  one as it starts. A free worker goes to a forced request first; then, while a
  reading reference is held and `Queen::show` names the page on screen, to that
  page and the pages around it, soonest needed first (`PageNeed` of
  `ehviewer-domain`: a page behind the direction of reading counts twice as
  far), as far as the preload window reaches; then to the other jobs in the
  order they started. So a download keeps its order without a reader and
  fetches a reader's pages first. No running transfer is cancelled for another
  page and no worker is kept free.
- A job that is not forced also looks, while it waits, whether its page is
  stored, on at most four looks at once. A stored page is finished without a
  worker. A page a download has only in the read cache is not stored yet: its
  job copies it with a worker.
- Token resolution and the pause of `Config::delay` between site requests are
  serialised among the jobs that have a worker.
- The read cache evicts pages. In read mode a request or preload of a finished
  page that is stored no more resets it and fetches it again.
- A job that leaves the preload window fails its page as cancelled, unless a
  newer job of the page has taken its place.
- A request fetches a failed page again, and a stored page when it forces.
  This holds in download mode too, where any other request waits for the job
  the page has: a gallery ends when every page is stored or failed, so a page
  that is reset needs a job. Such a fetch asks the site like any other and can
  spend image quota.
- A page token comes from the metadata file, the multi-page viewer (when
  available) or the preview page that lists it, tried twice; the file is read
  from the download directory, else the info cache, and is written back when
  the queen stops. A stopping download queen with `save_as_cbz` whose
  directory holds `<gid>.cbz` writes neither `ComicInfo.xml` nor the file, only
  the info cache. The token of a page the site calls invalid is removed from
  the queen and from the info cache.
- A page job of a downloading queen that finds its page neither in the
  directory nor in the read cache gets its token and then looks among the pages
  of earlier versions, which the queen asks for once per download run. A stored
  page with that token is copied through a `.tmp` file under this gallery's
  page number with its own extension, with no request for the page and no
  pause. With original images wanted it is taken only when its SHA-1 starts
  with the token. A forced request takes none. Any failure falls back to the
  fetch and leaves no file; a cancelled job ends once its copy has stopped.
  While such pages are at hand, the site reads of page tokens are paced by
  `Config::delay` themselves.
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
  logged and stays. In download mode a page is finished only once its file is
  in the directory: one whose transfer began before the download is copied from
  the read cache, or fails. It also drops the page's read-cache entry, which
  would be read ahead of the file. The metadata file and `ComicInfo.xml` are
  written through a `.tmp` file too. The caches read and write the contents of
  their files outside the lock of their index, each write through a scratch file
  of its own; opening a cache evicts down to its limit, and the order of use
  outlives the process through the files' modification times. A read mode queen
  that receives a download reference copies cached pages into the directory
  instead of fetching them again.
- A queen whose download directory is removed lets go of it: finished pages that
  are not in the read cache are not stored any more and are fetched into the
  read cache when they are requested.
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

- The info cache is written by merging: `BlobCache::update` takes turns, and a
  queen or a token reader keeps the page tokens the other stored. A queen fills
  the holes of its metadata file from the cached tokens.

## Checks

Tests run the queen against loopback servers (`Config::routes` sends the site's
hosts to them) and temporary directories.
