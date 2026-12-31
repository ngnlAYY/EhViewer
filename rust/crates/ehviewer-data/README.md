# ehviewer-data

The data services around the site engine: what the application does with an
engine result before it is shown and after the user acts on it. A `Data` value
holds an `ehviewer_engine::Engine`, the writer of the current `EhDatabase`
(`ehviewer-storage`) and the settings file (a `SharedPreferences` handle of `ehviewer-preferences`,
shared with the other parts of the application); its API is
plain async and sync Rust with typed results and no UI. Depends on
`ehviewer-domain`, `ehviewer-net`, `ehviewer-engine`, `ehviewer-storage`,
`ehviewer-preferences` and `ehviewer-locks`, plus `fancy-regex`, `futures-util`, `log`, `serde`,
`ciborium` and `tokio`'s `rt`, `sync` and `time`.

## Modules

- `listing`: `list_url` and `favorites_url` (the request URL of a list query on
  the stored site, the session's sign-in state and the language filter),
  `gallery_list`, `favorites`, `cloud_favorites`. The stored filters
  drop galleries by title and uploader before the metadata fill and by uploader,
  tag and namespace after it. The fill runs when the filters need tags no
  gallery shows, when page counts are shown and none is known, or when a gallery
  is rated; its referer is the list URL and its posted time is local time. A
  gallery the site lists as no favorite shows the local slot when it is a local
  favorite; a gallery the fill did not touch gets its language inferred from
  title and tags. A list the filters empty has no previous or next page. A cloud
  favorites page is not filtered; `cloud_favorites` also stores the category
  names, counts and their total in the settings.
- `detail`: `gallery_detail` reads a detail page, notes its event pane and passes
  its notice to the caller's callback before any later step can fail, fills
  it with `fill_detail` (language code, simple tags with `_` for weak ones,
  local favorite slot) and filters its comments. The detail cache keeps the 25
  latest pages with SIEVE eviction (`cache`); `cache_detail`, `cached_detail`
  (which shares the page) and `forget_detail` are its API.
- `library`: `record_history` stores the gallery and a history row at the
  current time (one row per gallery, no size limit); local favorites are added
  with `add_local_favorites`, tested with `is_local_favorite` and removed
  through the favorites changes; `local_favorites` pages them newest first, narrowed by a
  full-text keyword, with `local_favorite_count` and `random_local_favorite`;
  `read_page` is the page the reader stopped at, `note_read_page` makes a page
  readable at once and `store_noted_page` stores it (`put_read_page` does both);
  `adopt_read_page` stores one only for a gallery that has none;
  `read_events` publishes each stored position. `history_versions` and
  `local_favorite_versions` give the identifier and token of every entry.
  `history_first` and `history_after` page the history, newest visit first, or
  the galleries whose title matches a keyword (`HistoryPage`: the galleries, the
  count and the key of the next page); `delete_history` removes one gallery
  from the history and `clear_history` all of them.
- `favorites`: `modify_favorite` plans one local or cloud transition
  (`ehviewer_domain::library`), runs its single effect, updates the gallery and
  publishes a `FavoriteStatus`: it updates the cached detail, feeds every
  `FavoriteEvents` subscription (`favorite_events`) and stores the slot of the
  gallery in the database. `run_favorite_batch` executes a
  `favorite_batch::Plan`; its bulk move or deletion only checks that the
  site took it, and an upload removes the local rows after every addition is
  taken.
- `filters`: the stored filters (`filters`, `add_filter`, `toggle_filter`,
  `delete_filter`) and `filter_comments`: the score threshold of the settings, the
  commenter filters and the comment filters, whose expressions are
  `fancy-regex` patterns evaluated on the comment body, written in the Java
  syntax (see "Comment filter expressions"); an expression the engine rejects
  is `Error::Pattern`, which `check_comment_pattern` answers before one is
  stored.
- `quick_searches`: `quick_searches`, `add_quick_search`,
  `remove_quick_search`, `save_quick_search_order`, over
  `ehviewer_domain::quick_search` and the storage lists.
- `search_history`: `SearchHistory` over the writer of the current
  `SearchDatabase`: `suggestions` (the recent searches for a blank prefix,
  otherwise those that start with it), `record` (dated by the `Clock`),
  `delete` and `clear`.
- `remembered`: `Remembered` over the `Remembered` preferences file: the
  search category and the advanced search options (`AdvancedSearch`: minimum
  rating and page range), each stored as a CBOR byte array under
  `SearchCategory` and `AdvancedSearchOption`; a value of another shape is
  `Error::SettingType`.
- `versions`: `Versions`, what is known of gallery versions, in a preferences
  file of its own (one CBOR value): the newest version of each gallery known to
  be replaced, the links `earlier -> newer` the user followed and the wishes to
  delete an earlier download, each with the time that download was added, the last answer about deleting an earlier version and the
  time of the last complete automatic check.
  `ancestors` gives the versions a gallery succeeds by both the links and the
  records, highest gallery id first. It is
  the engine's `VersionSink`. An answer of
  the metadata API replaces or removes a record; a detail page only raises it;
  what pointed at a replaced gallery points at its replacement. At most 4096
  records, 512 links besides those a wish names and 512 wishes are kept; tokens
  have at most 32 bytes. `set_wish` and `clear_wish` wait for the disk, the
  other changes are written behind. A file that is no preferences document is
  removed, a value that does not decode reads as nothing known, and a file that
  cannot be read reads as empty and is not written. `Versions::check` asks
  about galleries in requests of 25 (`CheckRun::step`): the checks of one store
  take turns and together send four requests, then pause five seconds; dropping
  a step sends nothing further. `Versions::turn` gives other requests a turn at
  the same pace.
- `dawn`: `check_dawn` (the daily news read for a signed-in account once per
  UTC day) and the last-seen day in the settings. Notices are returned as HTML
  for the caller to show; the settings can hide the monster event.
  `Schedule::plan` is the periodic job that runs the check: one run per 24
  hours (`PERIOD`), first at the next local time of day (seconds after
  midnight) of a `Clock`, whole seconds; the time is resolved on the local
  date of today with `Clock::local_to_epoch`, so a change of the clocks moves
  the delay. `OutOfDay` is a time outside one day.
- `session`: the account's session. `SessionController` serializes restore,
  sign-in, guest mode, sign-out and the profile refresh behind a mutex and two
  counters. A change that replaces the session advances the generation;
  `begin_sign_in` clears the previous identity and returns a one-shot
  `SessionAttempt`; `finish_sign_in` commits only while the attempt's
  generation is current, so a sign-out or another sign-in makes the remote work
  of a stale attempt harmless, and a used attempt never commits again.
  `refresh_profile` stores a profile only while the account stays signed in and
  no other change or profile read began. Each change reads the stored state
  through a `SessionStore`, plans it with `ehviewer_domain::session::lifecycle`
  and applies the plan in a task that outlives its caller, so the stored flags
  never disagree with cookies already removed. `post_login` runs the four
  follow-up requests of `ehviewer_domain::session::sign_in` at once (the
  profile, the news page, the public site's settings page and the settings
  page of `ExHentai` as the probe), flushes the cookies after the flagged
  ones, logs a failed request unless it is the probe, and lets
  `authentication` decide the account name and the site. `refresh_account`
  and `avatar_failed` (a 404 of the avatar image) refresh the profile.
  `Data::user_config` reads a site's settings page and stores its ten favorite
  category names in `fav_cat_0` through `fav_cat_9`.
- `settings`: `Settings`, the typed accessors over the preferences file. An
  absent key reads as the setting's default and a value of another type is
  `Error::SettingType`. `TypedRead` reads catalog settings from loaded
  preferences, strictly (`WrongType`) or falling back to the default.
- `clock`: `Clock` (time and local offset), `UtcClock`, `Zone` (the offset of a
  time zone at an instant), `LocalClock` over a `Zone`, `Clock::local_to_epoch`
  (a local date and time to an instant; a time in a daylight-saving gap moves
  forward, an overlapping time takes the earlier instant), `format_file_time`
  (`yyyy-MM-dd-HH-mm-ss-SSS` in local time) and `format_posted`
  (`yyyy-MM-dd HH:mm`).
- `error`: `Error`.

## Comment filter expressions

A comment filter is a `fancy-regex` expression searched in the comment body,
case-sensitive, with no flags set. It covers what `java.util.regex` defines for
lookahead and lookbehind, backreferences and named groups, lazy and possessive
quantifiers, atomic groups, class union, intersection and nesting, POSIX and
Unicode property classes, scripts, inline flags, `(?iu)` and anchors; `\w`,
`\d`, `\s`, `\b` and `(?i)` are Unicode-aware. A search that exceeds the
engine's backtracking limit finds no match. The parity lane
`tools/parity/java-regex` runs a corpus through the JDK and the Rust test replays it.
Where the syntax differs:

- `$` matches only at the end of the text, not before a final line terminator;
  `.` matches every character but `\n`.
- `\Q..\E`, `\cX`, octal `\0nn`, `\N{name}`, `\X`, `\p{InBlock}`,
  `\p{^L}` and `(?d)` are errors.
- `\h` is a hexadecimal digit and `\v` a vertical tab; `\<` is a word start;
  whitespace inside a class is significant in `(?x)` mode.
- Accepted although the JDK rejects them: a brace that does not start a valid
  count (`a{`, `a{1,`, `a{,2}`), a count with its bounds reversed (`a{2,1}`),
  `(?P<n>..)` and `(?'n'..)` groups, group names that start with a digit or
  repeat.
- A lookbehind must have a bounded length.

## Behaviour

- The database is used one operation at a time and never across an await.
- A failed step stops the operation; steps already stored stay (as the storage
  operations document).
- Nothing logs or returns stored text in an error; no credential or cookie
  enters the session module.

## Checks

Tests run against temporary databases and settings files and loopback servers on
`127.0.0.1` that serve the parser fixtures of `ehviewer-net`; each rule has a
test.
