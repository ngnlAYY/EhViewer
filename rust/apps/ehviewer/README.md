# ehviewer (application)

Composition root of the Rust application and the UniFFI library the Compose UI
binds. It owns process entry, wiring and the typed FFI surface only; no product
or business rule lives here.

| Target | Output | Use |
| --- | --- | --- |
| library `ehviewer` (cdylib + staticlib + rlib) | `libehviewer.so`, a static library for iOS | Loaded by `MainActivity` in `android/`; Gradle builds it, and `gobley-uniffi-bindgen` generates the Kotlin bindings of `shared/` from it |

## Modules

- `services`: `Services::start(&dyn Host)` builds the application's services,
  independent of the UI toolkit, and returns the `Services` value the UI layer
  uses; `process()` is the one set per process (below). The value holds: the `Engine`, the `Data` services, the spider
  `Registry`, the download `Manager` (with its `Library`), the reader
  `Loaders`, the thumbnail `DiskCache` (80 MiB, `cache/thumb`) and the
  `Images` loader over it (`ehviewer-thumbnail`: the memory cache is a quarter
  of the heap, 15% on a low-RAM device, `Images::cover` builds a gallery's request with its download,
  and a downloaded gallery's thumbnail file is read from and written to its
  download directory), the
  `TagDatabase`, the shared settings handle (`SharedPreferences`), the
  settings read at startup (`Startup`), the `Updater` and the platform's scheduler
  of the daily event check. Settings are read where they are used: the
  spider queens read the worker limit, the delay, the multi-page viewer flag
  of the cookie jar and the site when each is created, the original-image
  switch per page job, the speed level per transfer and the site per request;
  the loaders read the preload count, the Japanese title and the decoder
  settings when each loader opens; the engine reads the desktop-site choice
  per request; the download manager reads the site when it writes an archive.
  A step that fails is a typed `services::Error` whose
  text carries no paths, values or cookies.
  - Before `start` returns, in order: the directories and the database file;
    the crash reporter and the panic hook; the settings file with its repairs
    (`repair`: the retired `use_rust_core*` switches are removed, tag
    translations turn on for a Chinese locale until the user chooses, an unset
    recent download label is reset while downloads group by label, an unknown
    default orientation is removed); the startup settings and the log switch
    (`save_crash_log`); the background runtime; the transport and engine
    (routed through `Environment::routes`); the `EhDatabase` writer; the data
    services; the daily plan in local time; the download location and the library
    (restoring the download list); the registry (worker limit, request delay,
    image kind and timeout speed level from the settings, the multi-page
    viewer when the Hath perks in the cookie jar include `q`); the queue, with
    `Host::attach_downloads`; the loaders, with `Host::platform_decoder`; the
    thumbnail cache and its loader; the tag database.
  - Then `background` runs on the runtime, and `start` does not wait for it.
    First the session restore (`session`: the `SessionController` of
    `ehviewer-data` over the settings file and the `Identity` cookies:
    `has_signed_in`, `need_sign_in`, the gallery site, the display name and
    avatar). Then, at
    the same time: the tag dictionary refresh (`tags`), the download
    preparation (the filter-mode default when labels exist, then
    `Library::read_metadata_from_local`, then `Services::initialized` is
    true), the trimming of the crash and parse-error directories to the ten
    newest files (`cleanup`), the download directory clean-up (the `.nomedia`
    marker follows `media_scan`, then both scratch directories are emptied)
    and the daily event check (`Data::check_dawn`) when `request_news` is on;
    its notices are read with `Services::take_event_notices`.
    `Services::wait_for_background` joins them.
  - `tags`: `TagDatabase` keeps the tag translations. A stored dataset
    younger than a day causes no request; otherwise the checksum is fetched,
    and a changed checksum fetches the dataset, which is staged, parsed and
    renamed into place before it is published. `translation` and `suggest`
    read the published index.
  - `crash`: `install` sets one panic hook that writes
    `crash-<yyyy-MM-dd-HH-mm-ss-SSS>.log` into the `crash` directory with the
    sections `TIME`, `PackageInfo`, `DeviceInfo` (with the memory lines) and
    `CrashInfo` (`PackageInfo` lists the build's commit and time), and then runs the previous hook; `set_enabled` follows the
    `save_crash_log` setting. `LOG` is the process logger switch: it forwards
    to the platform logger at every level for this application's targets and
    from warnings up for other crates while the setting is on, and silences
    the process while it is off. `redact` masks cookie, form and header
    credentials in every message and report.
  - `parse_errors`: `ParseErrorFiles`, the engine's `ParseErrorSink`. While
    `save_parse_error_body` (read at each failure; on when absent) is on, a
    response body that fails to parse is written into the `parse_error`
    directory as `<yyyy-MM-dd-HH-mm-ss-SSS>.txt`: the cause, a line feed, the
    body as received. `Services::start` sets it when the host has external
    files.
  - `zone`: `SystemZone`, the host's time zone for the daily schedule and
    the data clock; on Android the platform default zone through JNI.
  - `Host` is the platform port: its `Environment` (directories, external
    files and cache directories, package, build fields, Chrome version,
    database platform, display, memory, host routes), the cookie store, the
    `Identity` of the signed-in session (its cookies, their removal and their
    flush), the time zone, the platform's `Locations` (the download
    directories of a `Target`, the text a `Target` is shown as, the grants of
    document trees), the device log (`SystemLog`), an optional platform
    image decoder and the attachment of the download service. `Services::moving`
    is the `Location` the download manager reads; it can be replaced while
    downloads run. `Desktop` keeps the files under the per-user data
    directory (`$XDG_DATA_HOME` or `$HOME/.local/share`, then the application
    id), uses a `MemoryJar`, reports its RAM from `/proc/meminfo` (-1 when unreadable)
    and reaches directories only.
    `services::android::Android` (Android only) reads the directories and
    device facts through `ehviewer_android::environment`, keeps cookies in the
    `WebView` jar, reaches a `file` location by path and a `content` location
    through the Storage Access Framework, installs the download service with
    the `Manager`, and gives the reader the platform decoder for the device's
    API level.
  - `DailyScheduler` is the platform's scheduler of the daily event check
    (`Host::daily_scheduler`, `Android` only): one unique periodic job that
    runs at the configured local time of day (`ehviewer_data::dawn::Schedule`,
    daylight saving included) while the network is connected, replaced by a new
    schedule and cancelled by none. `Services::start` schedules it from
    `request_news` and `request_news_time` before it returns;
    `Services::start_for_job` is the start in a process the scheduler started
    for the job, which does not schedule it again.
    `Services::request_news(enabled, time_of_day)` is the call the settings
    screens make when the switch or the time changes (through `Configuration`): it validates the time (`Error::Setting`
    outside one day), stores both settings and reschedules or cancels the job.
  - `changes`: the settings the screens change with effects beyond the file;
    `Changes` holds the parts they run on, so the screens' `Configuration` and
    `Services` make the same calls.
    `Services::set_gallery_site(site)` stores the site and, when the account is
    signed in and the site changed, reads the new site's settings page, which
    stores the favorite category names (a failed read is logged, not an error);
    `set_save_crash_log` applies the crash-log switch at once.
  - `session`: `Store` keeps the session in the settings file and the `Identity`
    cookies for the `SessionController` of `ehviewer-data`
    (`Services::session`); `Host::web_pages` supplies the `WebView` of the
    sign-in page where the platform has one (the activity's on Android).
  - `effects`: `Host::effects(sink)` supplies the platform effects of
    `ehviewer-effects` (the Android implementation of `ehviewer-android`, the
    desktop clipboard and URL opener, or `Unsupported` for a host that has
    none). `Services::effects` is the port the screens call;
    `Services::take_events` returns the `Events` once, where a picked
    directory, a permission answer or an authentication result arrives with the
    ticket its request returned.
  - `process`: `Process` holds the services of one process. `services(start)`
    runs `start` for the first caller, makes concurrent callers wait, and
    returns the same `Arc<Services>` to every caller; a failed start stays the
    typed `Error` every caller gets as a reference. `process()` is the
    holder of the running application: the activity, the download
    service attachment (inside `start`) and the daily check worker all use it.
  - `update`: `Services::updater` is the updater of `ehviewer-updater` over the
    engine, the shared settings handle, `Host::update_endpoint` (the GitHub API
    of the package's repository) and the installed build (package name and
    version name of the environment, the running library's ABI, and the commit,
    its time and the channel of `services::Build`, which `build.rs` embeds from
    `EHVIEWER_COMMIT_SHA` and `EHVIEWER_COMMIT_TIME` or the checkout's `HEAD`;
    a build with `EHVIEWER_RELEASE` set is a release, any other a snapshot). It runs nothing by itself: the screens call `check`
    (the startup check is `check(false)` with a network), `download` into
    `Layout::update_package` (`temp/update.apk`, emptied at startup) and
    `install`.
  - `Layout` is `databases/eh.db`, `databases/search_database.db`,
    `files/datastore/<application id>_preferences.preferences_pb`,
    `files/datastore/Remembered.preferences_pb`,
    `cache/image_cache`, `cache/spider_info_v2_1`, `cache/thumb`,
    `cache/temp`, `files/tag-translations`, and below the external
    directories `files/crash`, `files/parse_error` and `cache/temp`.
  - `Target` is the download location the settings name (`image_scheme`,
    `image_authority`, `image_path`, `image_query`, `image_fragment`): none
    selects the default directory, `file` a directory, `content` a document
    tree.
- `screens`: `Services` as the `Env` of the screen models, `start_navigator`
  and `shell_config(services, Facts)`, which reads the shell's configuration
  from the stored settings (`need_sign_in`, `launch_page`, the app-link and
  metered-network switches, whether the platform can authenticate) and the
  platform's facts (network, API level, benchmark build).
- `ffi`: the UniFFI surface, the navigator and the application root.
  `Shell::start(locales, facts, restored, listener)` returns the shell object
  at once; on a worker thread it starts the services of the process, then the
  navigator over them (the `PlatformFacts` of the device, the `SavedStack`
  the platform's saved state kept), reports the content composed so the shell
  handles its launch intent, and spawns the pump on the services' runtime
  (`Shell::with_launcher` takes another start for tests). The non-Android
  start reports that the platform is not available.
  - `snapshot()` is a `ShellSnapshot`: the navigator's revision, the resolved
    locale, the `Phase` (`Starting`, `Ready`, `Failed { message }`), the back
    stack (`StackEntry`: the entry's id, never reused, its typed `Destination`
    with its arguments, its title and whether it is the bottom entry) and the
    `RootSnapshot`: the drawer (`DrawerEntry` values with their label from
    `ehviewer-i18n` in that locale and whether the current screen is theirs,
    whether the drawer is open, whether its gestures are on), whether the
    session still needs a sign-in, the notification permission, the URL
    prompt (a link the site does not read, with its title), whether Back
    does anything in the application, and the root's own surfaces: the
    snackbar showing (`SnackbarSnapshot`: a serial that is new for every
    snackbar, its text and action label in that locale, whether it has a
    dismiss button and whether it stays until it is dismissed), the dialog of
    a startup check (`RootDialog`: the invalid download location, the
    unverified app links with their "don't show again" box, a new release
    with its version and changelog), the toast to show, the bottom padding
    floating buttons keep above the snackbar host and whether the application
    lock covers everything. An entry's title is the text of the
    top bar from `ehviewer-i18n` in that locale: the drawer label of a drawer
    destination, the title of the screen for the others; the gallery list, a
    gallery's detail, the page resolver and the readers have an empty title,
    because their screens show their own content.
  - Inputs: `select(destination)` (opens a drawer entry, closes the drawer),
    `drawer_settled(open)`, `back()` (closes the drawer, goes back inside a
    screen, pops the stack; `false` when the system handles it),
    `open_url(url)`, `open_intent(ShellIntent)`, `receive_intents()` (takes the
    intents the activities delivered to the platform's queue),
    `confirm_url_text(text)`, `dismiss_dialog()` (the URL prompt or the
    startup dialog), `confirm_dialog()`, `cancel_dialog()`,
    `check_app_link_box(checked)`, `tip(message, use_toast)` (a screen's tip:
    a snackbar that replaces the earlier tip, or a toast),
    `snackbar_finished(serial, performed)` (a snackbar the shell replaced
    meanwhile is ignored), `snackbar_measured(height)`, `toast_shown(id)`,
    `resumed()` and `paused()` (the activity's lifecycle, which starts and
    cancels the clipboard check and tells the lock when the application was
    left), `lock_focused()` (the window gained focus under the lock, which asks
    to authenticate with the title `settings_privacy_require_unlock`),
    `ask_notifications()`, `save_stack()` (the `SavedStack` of destinations for the platform's saved
    state) and `set_locales(locales)`. A call before the services run does
    nothing. Every input pumps the navigator.
  - `ShellListener` has `changed()` (the snapshot moved) and
    `entry_changed(entry)` (the view data of an entry moved; `changed` is
    called for the same change). Both are called after the change, on an
    arbitrary thread, with no lock held. The navigator is pumped on the
    services' runtime when its revision moves, when a screen's work delivers a
    result (`ehviewer_screens::scope::delivered`) and every 250 ms for the
    sources that cannot wake it (the platform's answers, the page events of a
    `WebView`); the listener is called only for what moved, never per frame.
  - **Screen surfaces.** A screen model reaches Kotlin as a `uniffi::Object`
    handle for one entry: it holds an `Access` (`Shell::access(entry)`), its
    `snapshot()` calls `Access::read::<Model>` and builds the screen's records
    from the model's view data, each input is a method that calls
    `Access::write::<Model>` (which pumps and notifies), and a handle is found by
    the entry id of the stack snapshot; `entry_changed(entry)` tells Kotlin to
    read its snapshot. Types the screen holds with `usize`, borrowed or
    trait-object fields are mirrored as records and enums in `ffi`; no other
    crate depends on `uniffi`. The root has no entry: `Shell` is its surface.
    Every failure text of a snapshot (a list, detail or preview failure, a
    notice, the sign-in dialog, the limits answer, a failed page, the reader's
    failure and password error, the progress error, the update failure of the
    root's snackbar) is built in the shell's locale: the catalog string of the
    failure's key (timeout, quota, funds, Cloudflare, IP ban, parse error), or
    the text the site, the transfer or the storage gave; a failure without a
    message shows the catalog's unknown-error text.
    Each `SavedEntry` of the saved stack holds its destination and, as text the
    platform stores unchanged, what the screen kept (`Saved::encode`); a text
    `Saved::decode` cannot read restores the screen without it.
  - `Reader::open(shell, entry)` is the handle of a reader entry (a gallery or
    an archive). `snapshot()` has the body (opening, the password prompt, the
    pages with their states and the reading position, or the failure), the open
    dialog or sheet (settings, page actions, password), the notice and the
    stored settings; `texts()` has the screen's strings in the shell's locale.
    The inputs are `page_visible`, `page_shown`, `slider_to`, `tap` and
    `double_tap` (tap zones and the zoom reading), `key`, `wheel` (the
    pager's mouse wheel), `toggle_bars`,
    `retry`, `password_entered`, `set_flag`, `set_choice`, the settings and
    page-action calls, and `take_moves` for what the viewer is asked to do. A
    page's pixels come through `page_image(index)` (a `DecodedImage`, pinned
    until `page_released(index)`); a ready page lists how long its frames
    show and how many times they play, and the other frames of an animated
    page come through `page_frame(index, image, frame)`.
  - `Shell::sign_in(entry)` and `Shell::web_view_sign_in(entry)` return the
    handles of the sign-in screens. `SignInScreen::snapshot()` is a
    `SignInSnapshot` (`None` once the entry left the stack): the screen's texts
    from `ehviewer-i18n` in the shell's locale (`SignInTexts`), the error flags
    of both fields, the password's reveal mode and trailing `PasswordIcon`, the
    spinner, the busy flag, the failure `SignInDialog` (title, the failure's text,
    a line feed and the hint to sign in through the `WebView`, the button's text)
    and the focus-clear counter. Its inputs are `set_username`, `set_password`
    (the text goes to the model as typed and is in no snapshot, log or `Debug`
    output), `submit`, `enter_guest`, `toggle_password_visibility`,
    `open_registration`, `open_web_view` and `dismiss_failure`.
    `WebViewSignInScreen::snapshot()` is a `WebViewSignInSnapshot` (whether the
    platform has a `WebView`, whether it is shown, the `PageLoading` state, whether
    Back goes inside the page and the page's last error code); its one input is
    `place(PageArea)`, the window rectangle in pixels the page fills. The platform's
    `WebView` belongs to `ehviewer-android::webview`: its Java clients report the
    page events to the model, whose page rules decide the cookies and the
    completion; Back reaches the model through `Shell::back`.
  - `Shell::gallery_detail(entry)`, `Shell::comments(entry)` and
    `Shell::progress(entry)` return the handles of the gallery detail, the
    comments and the page-link progress screens. `GalleryDetailScreen::snapshot()`
    is a `DetailSnapshot` (display-ready texts from `ehviewer-i18n` and
    `readable_time`: the load state, toolbar, info card, body buttons, rating,
    tag rows, comment preview, preview grid with its columns from the thumbnail
    columns setting, the open dialog or notice, the
    `ActionsSnapshot` of the download's label question and notice, and the web
    page of the gallery, which the assistant sees); its
    previews are `PreviewKey`s that `ImageLoader::request_preview` loads and
    `prefetch` / `prefetch_previews` warm, and every input (reading, downloading,
    rating, favorite slots, tag votes and menus, archives, torrents, the
    read-from answer, the uploader filter, newer versions, copy and share) is a
    method. `CommentsScreen::snapshot()` is a `CommentsSnapshot` (the comment
    cards with styled runs and links, their images with the link around them
    and the pixel size `comment_display::display_size` reads from the name,
    the composer with the draft's styles in UTF-16 units and the formats of
    its text menu, dialogs and notice) with `take_scroll` for the one-shot
    scroll target; its inputs are the draft and a format of a selection (each
    answering the draft's styles), send, the comment and author taps, `pick_action`, `confirm`, `more`, `pull`
    and `link_tapped`. `ProgressScreen::snapshot()` is a `ProgressSnapshot`
    (the resolving, invalid-link or failed state with its text) and `retry`.
 of my tags and of the user
    configuration page. `SitePageScreen::snapshot()` is a `SitePageSnapshot`
    (`None` once the entry left the stack): whether the platform has a
    `WebView`, whether it is shown, the `PageLoading` state, whether Back goes inside the page, the page's
    last error code, whether the apply action shows (the user configuration page)
    and the apply tip as text until it is read. Its inputs are `place(PageArea)`,
    the window rectangle in pixels the page fills (the first one shows the
    page), `apply` (the page's own apply control is pressed and the screen
    leaves) and `dismiss_notice`; Back goes through `Shell::back`, inside the
    page while it has history. Leaving the user configuration page writes the
    cookies to persistent storage and the `WebView` is removed with the entry.
  - `GalleryList::open(shell, entry)` is the surface of the gallery list
    screens (the home list, the subscriptions, What's hot, the toplists and the
    lists a link or a search opens). `snapshot()` is a `GalleryListSnapshot`:
    the title and the search bar's hint, the `ListLayout` (list or grid mode,
    the grid's columns, the wide columns, the thumbnail size), the `ListBody`
    (`Rows`, `Spinner`, `Failed` or `Empty` with their texts), the `ListFooter`
    (nothing, loading, or the failure of the next page with its retry text),
    the `GalleryItem` records, whether the list is refreshing and offers the
    pull, the counter that moves the list back to its top, the action buttons
    (`ListFab`) with their hidden and expanded state, the page or date
    `ListDialog` (the date dialog offers the days `catalog_state::seek_days`
    gives: from 2007-03-21 to yesterday in UTC), the `ToplistSheet` of a toplist and the `ActionsSnapshot` of the
    long press (the `ActionSheet` question or menu and the notice). A
    `GalleryItem` carries the display-ready texts of the gallery (title,
    uploader, the pages, led by the page read where the reading progress
    setting shows it, the posted time from `readable_time`, the language,
    the favorite slot's name), the category badge with its `category_colors()`
    color, the rating, the favorite and download marks and the
    `ThumbnailKey`. Inputs: `item_shown(index)` (the last gallery on screen;
    pages load near their edge), `retry()`, `pull()`, `open_item(index)`,
    `long_press(index)`, `pick_toplist(keyword)`, `fab(ListFab)`,
    `set_fabs_hidden`, `set_fabs_expanded`, `submit_page(input)`,
    `pick_date(date)`, `cancel_dialog()`, `set_grid(grid)` (stored as the list
    mode) and the action sheet's answers (`pick_action`, `pick_download_label`,
    `pick_favorite_slot`, `confirm_remove`, `pick_move_label`, `dismiss_sheet`,
    `dismiss_notice`). While the action buttons are expanded the list handles
    Back: the application snapshot's `back_enabled` is set and `Shell::back()`
    folds the buttons before it leaves the screen. `prefetch(index)` returns the keys of the galleries
    around `index`, for the image loader to warm.
  - `FavoritesScreen::open(shell, entry)` is the surface of the favorites
    screen. `snapshot()` is a `FavoritesSnapshot`: the title (the list's name
    from the catalog or the category's name the site gave, with the keyword when
    the query has one), the search bar's hint, whether the bar is expanded and
    its text, the `ListLayout`, `ListBody`, `ListFooter` and the counters of the
    gallery list, the `FavoritesItem` records (a gallery list's `GalleryItem`,
    the favorite's note and whether the favorite is selected), whether the list
    is refreshing, keeps its place on a reload, the counters that move it to its
    top and bring the search bar back, whether anything is selected, whether the
    drawer can be swiped open, the action buttons (`FavoritesFab`: shuffle, go
    to, refresh and last page, or select all, download, delete and move while
    anything is selected) with their hidden and expanded state, the category
    sheet (the `FavoritesSheetRow` records of the local favorites, and when
    signed in every cloud favorite and the ten cloud categories, each with its
    name, count and whether the list shows it), the `BarSnapshot` of the search
    bar (expanded, the text, the `SuggestionRow` records, whether the image
    search is offered), the `FavoritesDialog` (the date with the days of
    `seek_days`, the delete question with its count, the places to move to,
    the recorded search's deletion), the notice of a
    failed batch, the `ActionsSnapshot` of the selection's download (its label
    question and notice) and the `AccountSnapshot` of the account button. Inputs:
    `item_shown(index)`, `retry()`, `pull()`, `tap(gid)` (selects or deselects
    while anything is selected, otherwise opens the gallery's detail),
    `long_press(gid)` (selects), `pick_category(category)` (the site's number: -2
    local, -1 every cloud favorite, 0 to 9), `fab(FavoritesFab)`,
    `set_fabs_hidden`, `set_fabs_expanded` (closing the menu clears the
    selection), the bar's `set_search_text`, `set_search_expanded`, `submit`,
    `tap_suggestion`, `delete_suggestion`, `answer_search_delete` and
    `open_image_search`, `pick_date(date)`, `confirm_delete()`, `move_to(row)`,
    `cancel_dialog()`, `dismiss_notice()`, the label question's
    `pick_download_label(row, remember)`, `dismiss_sheet()` and
    `dismiss_sheet_notice()`, the account button's inputs of `ListSearch` and
    `prefetch(index)`. While the search bar or the action menu is
    open the screen handles Back and the drawer's gestures are off.
  - `ListSearch::open(shell, entry)` is the search of a gallery list screen
    (the same entry as its `GalleryList`). `snapshot()` is a
    `ListSearchSnapshot`: the `SearchBarSnapshot` (whether the bar is expanded,
    the text, the `SuggestionRow` records with their `SuggestionSource` (an
    opened gallery link, a recorded search, a tag or a download label) and hint, whether the image
    search is offered), the `FilterSnapshot` (the ten `CategoryChoice` chips with
    the selected first, the language and rating `MenuChoice` menus, the page
    range chip's text and the `AdvancedChoice` switches), the `QuickSnapshot` of
    the quick search sheet (the texts, the `QuickChoice` rows, the tip of an
    empty sheet), the `SearchDialog` (the page range with its error, the quick
    search help, name and deletion, the recorded search's deletion), the notice
    and the `AccountSnapshot` of the account button (signed in or a guest, the
    avatar's address, the `AccountDialog` (the `LimitsBody` loading, failed or
    loaded with its `LimitsSummary`, the meter, the funds and the reset button,
    or the sign-in question) and the notice of a failed reset). All texts are
    in the shell's locale. Inputs: `set_expanded`, `text_changed`, `submit`,
    `tap_suggestion`, `delete_suggestion`, `answer_search_delete`,
    `open_image_search`; the filter's `toggle_category`, `set_language`,
    `set_rating`, `toggle_advanced`, `open_page_range`, `edit_page_range`,
    `submit_page_range`; the sheet's `quick_sheet_shown`, `quick_help`,
    `quick_add(first_visible)`, `submit_quick_name`, `quick_swiped`,
    `answer_quick_delete`, `quick_tapped`, `quick_moved`; `cancel_dialog`,
    `dismiss_notice`; the account button's `account_tapped`,
    `sign_in_confirmed`, `reset_limits`, `dismiss_account_dialog` and
    `dismiss_account_notice`. While the bar is expanded Back collapses it and
    the drawer's gestures are off.
  - `HistoryScreen::open(shell, entry)` is the history destination.
    `snapshot()` is a `HistorySnapshot`: the title and the search field's hint,
    the `HistoryBody` (`Rows`, `Spinner`, `Failed` or `Empty` with the text of
    nothing viewed or of no match), the `GalleryItem` records of the visited
    galleries (the page count reads `5/24P` where the settings show the reading
    progress), whether another page loads, the `ListLayout` of the rows, whether
    rows animate, the `BarSnapshot` of the search bar, the `HistoryDialog` (the
    clearing question or the recorded search's deletion), the notice of a failed
    read or deletion and the `ActionsSnapshot` of the long press. Inputs:
    `item_shown(index)` (the last row on screen; the next page loads near the
    end), `retry()`, `open_item(gid)`, `long_press(gid)`, `dismiss_item(gid)`
    (a swipe deletes the gallery from the history), `clear_tapped()`,
    `answer_clear(confirmed)`, the bar's `set_expanded`, `text_changed`,
    `submit`, `tap_suggestion`, `delete_suggestion`, `answer_search_delete` and
    `open_image_search`, `dismiss_notice` and the action sheet's answers
    (`pick_action`, `pick_download_label`, `pick_favorite_slot`,
    `confirm_remove`, `pick_move_label`, `dismiss_sheet`,
    `dismiss_sheet_notice`). While the bar is expanded Back collapses it and
    the drawer's gestures are off.
  - `ImageSearchScreen::open(shell, entry)` is the image search destination.
    `snapshot()` is an `ImageSearchSnapshot` (the heading, the picked image's
    address, the select button's text, whether the search runs and the
    notice); `select_image` opens the platform picker, `search` looks the
    picked image up and opens the list the site finds, and `dismiss_notice`.
  - `DownloadsScreen::open(shell, entry)` is the surface of the downloads
    screen. `snapshot()` is a `DownloadsSnapshot`: the title (the group shown,
    in `scene_download_title`) and the search hint, the `ListLayout`, the
    `DownloadsBody` (`Restoring` while the download list is prepared, `Empty`
    with its text, `Cards`), the `DownloadsCard` records, whether anything is
    selected, the `DownloadsFab` (hidden, expanded, the `DownloadsFabAction`
    list: shuffle, sort and filter, or the selection's select all, start, stop,
    delete and move), the `DownloadsMenu` texts, the `BarSnapshot` of the
    search bar (its suggestions start with the labels `label:` asks for), the `DownloadsSheet` of the groups (a
    `DownloadsGroupRow` for every download, for the downloads without a group
    and for each label or artist, each with its count) and the
    `DownloadsDialog` (sort, state, grouping, removal, move, label name with
    the rejection's text, label deletion, default label, reading progress
    reset, recorded search deletion) and the notice. A `DownloadsCard` carries the display-ready texts of
    the download (title, uploader, the state or `12P` / `5/12P` text, the
    `DownloadsProgress` of a running download with its counts, speed and
    fraction, the grid badge's page text), the category badge, rating, favorite
    mark, the `ThumbnailKey`, the `DownloadsButton` and the checked flag. The
    progress of running downloads reaches the snapshot as the manager's events
    arrive, never per frame. Inputs: `tap(gid)`, `long_press(gid)`,
    `open_detail(gid)`, `start(gid)`, `stop(gid)`, `fab(action)`,
    `set_fab_expanded`, `set_fab_hidden`, `toggle_grid`, the menu's `start_all`,
    `stop_all`, `start_all_reversed`, `reset_progress` and `confirm_reset`; the
    search's `set_search_expanded`, `search_text`, `submit_search`,
    `tap_suggestion`, `delete_suggestion`, `answer_search_delete` and
    `open_image_search`; the sheet's `show_all`,
    `show_ungrouped`, `show_group(name)`, `choose_grouping`,
    `choose_default_label`, `new_label`, `rename_label`, `delete_label` and
    `move_label(from, to)`; the dialogs' `sort_picked`, `state_picked`,
    `grouping_picked`, `confirm_remove(files)`, `move_to`, `confirm_label(text)`,
    `confirm_delete_label`, `default_label_picked`, `dismiss_dialog` and
    `dismiss_notice`. The default group's name, which no label may take, is the
    catalog's `default_download_label_name` in the shell's locale. While a
    download is selected or the search is expanded the drawer's gestures are
    off.
  - `Shell::images()` is the `ImageLoader` of the UI. `request(key, listener)`
    loads the thumbnail `ThumbnailKey { key, gid }` through the thumbnail loader
    (disk cache, a downloaded gallery's own file, the site) and answers once,
    on an arbitrary thread, with `ImageListener::loaded(DecodedImage)` (width,
    height and premultiplied RGBA) or `failed(ImageFailure)`; the returned
    `ImageTicket::cancel()` stops the request and its listener is not called.
    `request_picture(address, listener)` loads the picture at a URL, such as an
    account's avatar, through the site's client and answers the same way.
    `prefetch(keys)` fills the disk cache only. `memory_budget()` is the bytes of
    decoded images the UI's memory cache may hold (the budget of the image
    service) and `trim_memory(level)` passes the platform's memory pressure on.
    The decoded image is not kept in the core.
  - **Settings surfaces.** `SettingsPage::open(shell, entry, kind)` is the
    handle of the hub and the EH, privacy, advanced, download and about pages
    (`SettingsKind`); `FilterPage::open(shell, entry)` and
    `LicensesPage::open(shell, entry)` are the filter and the licenses pages.
    `snapshot()` is `None` once the entry left the stack. A
    `SettingsSnapshot` holds the rows, the busy text (the "Please wait" of the
    progress dialog while a task runs), the dialog and the notice, with every
    text in the locale of the shell; a page's title is its entry's
    `StackEntry.title`. A `SettingsRow` is
    one record for every page: its `RowId`, title, summary (`StyledText`:
    text with bold and strike-through spans in UTF-16 units), `enabled` and a
    `RowControl` (`Page`, `Action`, `Info`, `Link`, `Switch`, `Choice`,
    `Slider`, `Language`); the rows a page hides are not in the list. Inputs are
    `tap`, `open_link`, `set_switch`, `choose`, `slide`, `choose_language`,
    `confirm_dialog`, `other_dialog`, `dismiss_dialog`, `pick_item`,
    `pick_time`, `copy_cookies` and `dismiss_notice`; an input a page does not
    have does nothing. The `SettingsDialog` is a `Confirm`, a `SignOut` (the
    warning, the cookies as text, the buttons), a `Choose` or a `Time`. The
    `FilterSnapshot` holds the groups by mode, the add, delete and help dialogs
    and the notice; the `LicensesSnapshot` the libraries. The pages' platform
    work (pickers, permissions, the package installer, the browser) runs through
    the effects of the services and reaches Kotlin as the answers the
    activity forwards. The listener's `entry_changed(entry)` tells the handle of
    that entry to read again.
  - `Destination` mirrors the navigator's `Target` (the gallery list's query is
    `ListQuery`) and `ShellIntent` the shell's `Intent`. The navigator runs the
    shell's effects: the snackbars and toasts are numbered for the UI, the
    startup checks run in order (the download location through
    `Configuration::download_location_valid`, the app-link verification through
    `Effects::app_links_unverified` and the system's link settings through
    `Request::OpenSettings`, the update check through
    `Configuration::check_update`, and the confirmed release's backup, download
    and install), the clipboard is read 300 ms after a resume through
    `Effects::clipboard_url` and its hash stored under
    `clipboard_text_hash_code`, the metered network is read through
    `Effects::metered_network` and its panel opened through
    `Request::OpenSettings`, and the metered-warning and secure-screen settings
    are read again every 100 ms at most to follow their changes. The URL
    prompt and the copy to the clipboard run too. An image another application
    shares reaches the shell as `ShellIntent::SendImage` with the stream's URI
    text; the navigator reads the image through `Searches::image_hash`
    (`Effects::open_for_read`, SHA-1) on the services' runtime and opens the
    gallery list of the image search for that hash; an image that cannot be
    read is logged and the intents behind it go on.
  - `Appearance::open(listener)` reads the settings the theme takes from the
    settings file of the services (defaults before they run): `snapshot()` is
    a `ThemeSnapshot` (the `DarkMode` `FollowSystem`, `Light` or `Dark` from
    `theme_2`, `black_dark_theme`, `harmonize_category_color` and
    `animate_items`), `reload()`
    reads again and calls `AppearanceListener::changed` when the values
    differ. `category_colors()` lists the ten selectable categories and the
    unknown one with their upper-case labels and the badge colors of
    `ehviewer_domain::gallery_rules::category_color`.
- `entry` (Android only): the native methods of `NativeHost`.
  `install(activity)` initializes logging, installs the JNI runtime from the
  activity and the platform TLS trust of `ehviewer_android`, and installs the
  activity intent entries; it returns whether the entries are new, so the
  activity delivers its launch intent once per process. `release(activity)`
  drops the activity. Shortcuts that arrived before the services existed start
  their download commands once the services are up
  (`ehviewer_android::entry::apply_shortcuts`); a shortcut that arrives later
  does so as it is delivered, through the download service controller and
  without a screen.
- `daily_check_worker` (Android only): the native method
  `DailyCheckWorker.run(Context)` that the job scheduler's worker calls,
  possibly in a process with no activity. It installs the JNI runtime from the
  context and the platform TLS trust, takes the services of the process
  (`Services::start_for_job` when the worker started the process, with no
  activity), runs `Data::check_dawn` on them with the `WebView` session and
  posts the notice through `ehviewer_android::daily`. The result is a success
  or a retry request.
- `screens`: `Services` as the `Env` of `ehviewer-screens`: the runtime, the
  effects, the `Account` of the sign-in screens (the password sign-in and the
  sign-in through the site's page run `SessionController::begin_sign_in`, the
  site's sign-in request where there is one and `post_login`; the "Desktop
  site" switch is a write of the stored setting) and the host's `WebView`
  pages, the `Lists` of the gallery lists (a page loads through
  `Data::list_url` and `Data::gallery_list`; the recent toplist and the language
  filter are settings, the category and the minimum rating and page range are
  stored in the `Remembered` file, the advanced search-in flags live as long as
  the process, tag translations come from the tag dictionary) and the
  `Searches` of the search screens (the `SearchDatabase` is opened at start and
  a database that cannot be opened leaves the search bar without history; quick
  searches go through `Data`; tag suggestions come from the tag dictionary; the
  fingerprint of a picked image is the SHA-1 of the file `Effects::open_for_read`
  opens), the `Details` of the detail and progress screens and the `Comments`
  of the comments screen and the `Readers` of the reader screen (the loaders over
  `Loaders`, the archive a download holds, the saved archive passwords, the
  stored reader settings, a copy of a page in the shared temporary directory
  and the reading progress through `Data::put_read_page`),
  all over `Data`, the engine, the download manager, the
  spider registry and the thumbnail loader; a failed export's document goes
  through `Effects::delete_document`) and the `Downloads` of the downloads
  screen (over the download manager and its library, the settings file, and
  `Services::initialized` for the prepared list), the `Favorites` of the
  favorites screen (over `Data`: the local pages and their search, the cloud
  pages, the stored categories and `run_favorite_batch`, and the settings file
  for the category the screen opens with), the `Histories` of the history
  screen (over `Data` and the settings file) and the `Configuration` of
  the settings screens: stored values read and written through the settings
  file with the catalog's defaults (the update channel is the updater's
  setting), the account (the identity cookies and the restricted host's cookie
  in the cookie store, `SessionController::sign_out`, the favorite names), the
  calls of `Services::request_news`, `set_gallery_site` and
  `set_save_crash_log`, the search history's clearing, the tag dictionary's
  availability, the cloud favorites backup (`Data::favorites_url`,
  `Data::cloud_favorites`, `Data::add_local_favorites`), the updater's release
  check and package download, the build facts, and the download location
  (`Target` stored as the parts of its URI; `Host::locations` takes a document
  tree or proves a directory writable, and the app directory is the default
  download directory; a chosen location is reached first, stored, and then
  replaces the location the running download manager reads; the shown path of a
  tree is the path the platform maps it to). The log dump writes a zip of the
  files in the `parse_error` and `crash` directories (in the order of their
  names) and `logcat-<time>.txt`, which holds the package and device facts
  (`crash::Info`) and the device log (`Host::system_log`; `logcat -d` on
  Android) to the picked document (`Effects::open_for_write`). The database
  export and import stream the document through `Library::export_database`
  and `Library::import_database` (the scratch copy is `tmp.db` beside the
  database; what an import adds joins the download lists), and the backup
  before an update is `<time>.db` in the download location's root. The package
  install checks the downloaded file's package (`Updater::install`) and
  performs `Request::InstallPackage`; the desktop answers that it is
  unsupported and an Android that may not install packages yet opens the
  settings screen that allows it; the install then waits for the next
  `resumed` of the navigator (`Configuration::resumed`) and, with
  `Effects::may_install_packages` true, performs the request again, else fails
  as not allowed. `start_navigator` takes the platform's events (once per process) and
  starts the `Navigator` over the services with the `Screens` factory.

This is the only package that depends on `uniffi` and `android_logger`.

## Checks

Tests start the services on `Desktop` platforms in temporary directories: a first
start, a second start over the same state, restored downloads, a corrupt
database, unusable settings and unreachable locations, each background step
(repairs, session, tag refresh, trimming, `.nomedia`, scratch directories, the
daily check), the shared settings handle, the one set of services per process and
the daily job a recording scheduler receives (at start, in a job's process, at a
settings change). The crash handler and the log
switch run in their own test process (`tests/crash.rs`). They make no network
request: sites and the tag dataset are routed to loopback servers or a closed
loopback port. `python3 -B scripts/build_apk.py --abi arm64-v8a` builds this package through
Gradle and validates exports, ABI headers and the APK. Nothing is installed or launched. See [README.md](../../README.md).
