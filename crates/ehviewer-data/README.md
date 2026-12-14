# ehviewer-data

The data services around the site engine: what the application does with an
engine result before it is shown and after the user acts on it. A `Data` value
holds an `ehviewer_engine::Engine`, the writer of the current `EhDatabase`
(`ehviewer-storage`) and the settings file (`ehviewer-preferences`); its API is
plain async and sync Rust with typed results and no UI. Depends on
`ehviewer-domain`, `ehviewer-net`, `ehviewer-engine`, `ehviewer-storage` and
`ehviewer-preferences`, plus `regex-lite` and `tokio`'s `sync` channel.

## Modules

- `listing`: `gallery_list`, `favorites`, `cloud_favorites`. The stored filters
  drop galleries by title and uploader before the metadata fill and by uploader,
  tag and namespace after it. The fill runs when the filters need tags no
  gallery shows, when page counts are shown and none is known, or when a gallery
  is rated; its referer is the list URL and its posted time is local time. A
  gallery the site lists as no favorite shows the local slot when it is a local
  favorite; a gallery the fill did not touch gets its language inferred from
  title and tags. A list the filters empty has no previous or next page. A cloud
  favorites page is not filtered; `cloud_favorites` also stores the category
  names, counts and their total in the settings.
- `detail`: `gallery_detail` reads a detail page, notes its event pane, fills
  it with `fill_detail` (language code, simple tags with `_` for weak ones,
  local favorite slot) and filters its comments. The detail cache keeps the 25
  latest pages with SIEVE eviction (`cache`); `cache_detail`, `cached_detail`
  and `forget_detail` are its API.
- `library`: `record_history` stores the gallery and a history row at the
  current time (one row per gallery, no size limit); local favorites are added
  with `add_local_favorites`, removed with `remove_local_favorites` and tested
  with `is_local_favorite`.
- `favorites`: `modify_favorite` plans one local or cloud transition
  (`ehviewer_domain::library`), runs its single effect, updates the gallery and
  publishes a `FavoriteStatus`. `publish_favorite` updates the cached detail,
  feeds every `FavoriteEvents` subscription (`favorite_events`) and stores the
  slot of the gallery in the database. `modify_favorites` is the bulk move or
  deletion, prepared like a favorites page; `run_favorite_batch` executes a
  `favorite_batch::Plan`.
- `filters`: the stored filters (`filters`, `add_filter`, `toggle_filter`,
  `delete_filter`) and `filter_comments`: the score threshold of the settings, the
  commenter filters and the comment filters, whose expressions are
  `regex-lite` patterns evaluated on the comment body; an expression it rejects
  is `Error::Pattern`.
- `quick_searches`: `quick_searches`, `check_quick_search`, `add_quick_search`,
  `remove_quick_search`, `save_quick_search_order`, over
  `ehviewer_domain::quick_search` and the storage lists.
- `dawn`: `event_notice` (the monster event can be hidden), `check_dawn` (the
  daily news read for a signed-in account once per UTC day) and the last-seen
  day in the settings. Notices are returned as HTML for the caller to show.
- `settings`: `Settings`, the typed accessors over the preferences file. An
  absent key reads as the setting's default and a value of another type is
  `Error::SettingType`.
- `clock`: `Clock` (time and local offset) and `UtcClock`.
- `error`: `Error`.

## Behaviour

- The database is used one operation at a time and never across an await.
- A failed step stops the operation; steps already stored stay (as the storage
  operations document).
- Nothing logs or returns stored text in an error.

## Checks

Tests run against temporary databases and settings files and loopback servers on
`127.0.0.1` that serve the parser fixtures of `ehviewer-net`; each rule has a
test. The coverage gate requires 95% line and function coverage per source file.
