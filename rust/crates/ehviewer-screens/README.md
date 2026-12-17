# ehviewer-screens

The screen models: the stateful layer between the screen decisions of
`ehviewer-domain` and a renderer. It depends on no UI toolkit and no platform;
view data is semantic (rows, states, typed dialogs, text keys), never colors or
sizes. Depends on `ehviewer-domain` (the shell), `ehviewer-i18n` (the keys of
failure texts), `ehviewer-download` (the download
list's items, events and modes), `ehviewer-net` (the site's URL
grammars), `ehviewer-effects` (the platform port and its events),
`ehviewer-reader` (the page loaders), `ehviewer-signin` (the sign-in rules),
`ehviewer-thumbnail` (thumbnail requests) and `tokio`.

The list query of every gallery-list destination is
`ehviewer_net::gallery::list_url_parser::GalleryListUrlState`, because it is the
one value the site's URL parser produces and the list builders consume, so a
link, a keyword search and a saved list all name a list the same way.

## Modules

- `env`: `Env`, what the models need from the host: the runtime handle their
  work runs on, the platform `Effects`, the session operations of the sign-in
  screens (`Account`: a password sign-in, guest mode, the start of a sign-in
  through the site's page that returns a one-shot `Handoff`, and the stored
  "Desktop site" switch) and the platform's `WebView` of the sign-in page
  (`WebPages`, which opens a `WebPage`: its surface, its cookie store and its
  settings) and the gallery lists' port (`Lists`: a page load by query, the
  site, the recent toplist, the search options, tag translation and the random
  range of a shuffle) and the search port (`Searches`: the recorded searches,
  the tag suggestions, the quick searches, the save-progress choice and the
  fingerprint of a picked image) and the detail port (`Details`: the detail
  page with its cache, the history, the preview pages and the settings they
  read, a thumbnail request to warm, tag votes and ratings, the download list,
  the archive export, the uploader filter, the reading progress, the favorite
  changes, the favorite button's settings and change, the removal of a
  download and the gallery token of a page link) and the comments port
  (`Comments`: every comment, posting and editing, a comment vote and the
  commenter filter) and the torrent and archive port (`Transfers`: a gallery's
  torrents with the tracker key, its archive options with the funds, the
  archive request, the Japanese-title setting, the archive metadata setting
  and the metadata file of a requested archive) and the reader port
  (`Readers`: the loader of a gallery or of an archive, which may ask for a
  password through `Locked`, the stored reader settings, the platform's
  storage rules, the copy of a page for a share and the storing of the reading
  progress) and the downloads port (`Downloads`: whether the download list is
  prepared, the screen's settings, the list, the groups and labels, the queue
  commands, the notification permission question and the manager's events) and
  the favorites port (`Favorites`: the
  stored category, the cloud categories' names and counts, the pages of the
  local and the cloud favorites, the random local favorite and the batch
  actions), the history port (`Histories`: the paged history, optionally by
  title keyword, its two deletions and the settings the screen reads) and the settings
  port (`Configuration`:
  the stored values by catalog setting, the account, the calls a changed
  setting makes (the gallery site, the daily news, the crash log), the search
  history, the tag dictionary's availability, the log dump, the database export
  and import, the favorites backup, the updater's check, download and install,
  the build facts and the download location), the filter port (`Filters`:
  the stored filters, adding one, flipping and deleting) and the licenses port
  (`Libraries`: the libraries the application is built from, with their
  versions, licenses and web pages). `apps/ehviewer` implements them for its
  `Services`. A `Failure` is the text a screen shows for a failed operation:
  the `ehviewer-i18n` key of a catalog string (`Failure::keyed`, `key`), or the
  message the site, the transfer or the storage gave; `Failure::text(catalog)`
  renders it in the catalog's locale, and a failure without a message renders
  as the catalog's unknown-error text. The views carry the `Failure` itself
  (list, detail and preview bodies, notices, the sign-in dialog, the limits
  answer, the reader's body and password error, the progress problem, the
  update failure behind the root's snackbar), so the renderer's locale picks
  the text.
- `scope`: `Scope<M>` runs a screen's futures on the host's runtime and
  returns their results as messages; `delivered` wakes a host that pumps the
  screens when work of any scope delivered a result; dropping or cancelling it aborts the work
  in flight. A `Slot` names one logical request: `begin` supersedes the earlier
  ones, and a result whose `Token` is no longer the slot's latest never reaches
  the model.
- `search_bar`: `Bar<P>`, the search bar of the list screens, follows
  `ehviewer_domain::screen::search_bar`. It holds whether the bar is expanded
  and what it suggests; the screen keeps the field's text and runs the `Step`s
  each call returns in its own scope: a load of the suggestions (the screen's
  `Offer`s for the text, the recorded searches that start with it, the tags
  of its last word), a write of the recorded searches, a new text, a collapse,
  a search to apply, a question before a delete or a tapped offer.
- `router`: `Router` owns the platform's `Events`. A request that waits for the
  user is registered under its ticket with the entry and tag that asked;
  `drain` returns the answers for entries still on the stack and drops the
  others.
- `view`: `Changes` is the revision counter models and the navigator bump when
  view data changes; a renderer reads `revision` or waits on `subscribe`. A
  `child` counts one screen's changes and moves its parent too, so the
  navigator's revision follows every entry while each entry's own revision
  tells which one changed.
- `root`: `Root`, the application root the navigator holds. The sign-in gate
  (`SignInGate`) is closed while the session needs a sign-in and lifts when a
  sign-in or guest mode ends (`Command::SignedIn`): the stack then becomes the
  start destination a launch without the gate has, and an unusable launch-page
  setting leaves the gate closed. `drawer_screen` names the screens that
  register for the drawer (the gallery lists, the favourites, the history, the
  downloads); the navigator registers each while it is on the stack, and the
  shell's state decides the drawer's gestures. `Notifications` is the
  permission to post notifications: `ask_notifications` requests it once through
  `ehviewer-effects` where `Downloads::asks_notifications` says the platform
  asks, a refusal can be asked again, and the answer comes back by ticket under
  `NOTIFICATIONS_TAG`. The URL prompt holds the text of a link the site grammars
  reject until it is confirmed (the text goes to the clipboard) or dismissed.
  The tap on the notification of ended downloads opens the downloads and
  clears the count that notification keeps (`Downloads::forget_ended`).
  `View` is what the root shows: the drawer (`Drawer`: rows, open, gestures), the
  gate, the permission, the prompt and whether Back does anything.
- `navigator`: `Navigator` owns the shell's `State` and the back stack, one
  `Model` per `Entry`.
  - `start` builds the shell (start destination, restored top, launch intent)
    and the stack: the saved entries of a usable `SavedStack`, otherwise the
    shell's start destination. A `SavedStack` of another version or without
    entries is not usable.
  - `dispatch(Action)` updates the shell, applies its navigation effects
    (`Navigate`, `PopBackStack`, closing the drawer and the side sheet) and
    returns the others for the host.
  - `navigate(destination, single_top)`, `pop`, `pop_to(Screen)` and
    `open_url` (gallery list, then gallery detail, then reader page) change the
    stack and tell the shell the new top screen. An entry that leaves the stack
    is dropped with its model and its work in flight, and its pending platform
    requests are forgotten.
  - `pump` hands routed answers to their models, collects every model's
    `Command` (a platform request tagged by the model, a navigation, or leaving
    the stack) and performs them through `Env::effects` until none is left.
  - `save` returns the `SavedStack`: each entry's destination and what its
    model kept (`Saved`). The crate performs no IO; the host persists the value.
    `Saved::encode` writes a state as text for the platform's saved state and
    `Saved::decode` reads it back, `None` for a text it did not write.
  - `initialized` (the content composed, which starts the handling of the
    intents), `deliver(intent)`, `select(item)`, `drawer_settled(open)`, `back()`,
    `confirm_url_text`, `dismiss_dialog` and `ask_notifications` are the inputs of
    the application root; `root_view` is what it shows. `back` closes the open
    drawer, then lets the top screen take its own step back
    (`Model::handles_back` and `Model::back`: the `WebView` pages go back inside
    their history), then pops, and returns `false` when the system handles
    Back. The effects of the shell that need a screen to show them are left to
    the host. `revision` and `entry_revisions` tell what moved.
  - A model that takes over Back while its search bar is open also withdraws
    its drawer: `Model::drawer_wanted` says whether the screen's drawer gestures
    are on, and `pump` adds or removes the entry's drawer registration when
    the answer changes.
  - Where the device can authenticate, the navigator holds the `Lock` beside
    the stack and performs its requests in `pump`. `locked` says whether it
    covers the application (once the content composed), `resumed` and
    `paused` pass it the monotonic time, and `lock_focused(title)` reports the
    window's focus with the prompt's title.
  - `Factory` builds the `Model` of a destination (it is `Send`, so the navigator
    can live behind a lock); `Blanks` builds a `Blank` for every one.
  - `model` and `model_mut` return the model of an entry as its own type, which
    is how a renderer reads its view data and sends it inputs; `pump` then
    performs what the input asked for.
- `factory`: `Screens` builds the model of every destination
  (`SignInModel`, `WebViewSignInModel`, `GalleryListModel`, `ImageSearchModel`,
  `GalleryDetailModel`, `GalleryCommentsModel`, `ProgressModel`, `ReaderModel`,
  `DownloadsModel`, `FavoritesModel`, `HistoryModel`, `SettingsModel`, `EhModel`,
  `PrivacyModel`, `AdvancedModel`, `DownloadModel`, `AboutModel`, `FilterModel`,
  `SitePageModel`, `LicensesModel`).
- `sign_in`: `SignInModel` wraps `ehviewer_signin::state::LoginState`. The model
  owns the text of the two fields; the text goes to the session only when a
  sign-in starts and is never saved, logged or shown in `Debug` output.
  `submit` checks the fields and signs in through `Account`; the result decides
  the spinner (an accepted sign-in keeps it for the navigation that follows, a
  superseded one hides it) or a `FailureDialog` with the failure's text that
  keeps the form busy until `dismiss_failure`. `enter_guest` is busy until the
  session answers. `open_registration` asks the platform to open the
  registration page through `Effects`; `open_web_view` navigates to the
  `WebView` sign-in destination. `Saved::SignIn` keeps the form's flags, not the
  job, the dialog or the fields.
- `web_view_sign_in`: `WebViewSignInModel` wraps
  `ehviewer_signin::web_page::Screen`: it opens the platform's page, begins a
  session sign-in when the screen starts, completes it through the `Handoff`
  once a finished page shows the identity cookies, writes the "Desktop site"
  setting off when the page shows the Cloudflare clearance, and pops the screen
  when the sign-in is superseded, fails, cannot begin or the platform has no
  `WebView`. `place` gives the page its area, `back` goes through the page's
  history first, and leaving the stack removes the `WebView`.
- `gallery_list`: `GalleryListModel` serves the home, subscription, what's hot,
  toplist and search destinations. The query is the destination's
  `GalleryListUrlState`, saved with the keyword text. `paging` keeps the rows
  and the load states: pages of 25, a prefetch distance of 20, one load in
  flight, numbered links for a toplist and cursors for the other lists; each
  load moves the query as `list_paging::plan` says. A pull goes through
  `list_pull`; the go-to-page, last-page and date dialogs and the title go
  through `gallery_list::update`; a toplist pick stores the recent toplist.
  `View` holds the rows (a gallery and its thumbnail request), the title, the
  body (spinner, failure, empty, rows), the footer, the buttons, the dialog and
  the toplist sheet, the search bar, the search filter, the quick search sheet
  and the message being shown and the action sheet. A long press on a row
  (`long_pressed`) opens the `gallery_actions` sheet, and the host's favorite
  changes update the loaded rows. Leaving the stack cancels the load.
  - The search bar (`bar`) is a `search_bar::Bar` that offers a typed
    gallery or reader link: while it is expanded each change of the field loads the suggestions (a
    typed gallery or reader link first, then the recorded searches that start
    with the text, then the tags of the last word); a tap completes the text
    or opens the link; a submitted search collapses the bar, is recorded
    unless it is empty and applies like `search_applied`; the delete button of a
    recorded search asks first. `open_image_search` opens the image search.
  - The search filter (`filter`) holds the category chips, the language, the
    minimum rating, the page range (its dialog checks the range before it
    stores it) and the advanced switches. Each change goes to
    `Lists::set_search_options`, and a new search starts with them.
  - The quick search sheet (`quick`) follows
    `ehviewer_domain::screen::quick_searches`: it loads the saved searches,
    refuses an image search, names a duplicate, asks for a name (an empty or
    used one keeps the dialog open) and stores the list as a quick search
    that resumes after the first gallery shown; a swiped search is deleted
    after asking and the rest move up; a tap loads it in place, or opens
    it as another list on What's hot; `quick_moved` stores the rows a drag moved.
  - While the bar is expanded the model takes Back (it collapses the bar) and
    withdraws the drawer.
- `account_button`: `AccountButton`, the avatar button of the list screens'
  search bars, held by `GalleryListModel`. `View` says whether the account is
  signed in, its avatar's address, the dialog shown (the image limits or the
  sign-in question of a guest), the `Answer` of the limits (loading, failed or
  loaded, with `refreshing` while they load again) and the notice of a failed
  reset. A tap opens the limits of a signed-in account, which are fetched from
  the site with the funds, and the sign-in question of a guest, whose
  confirmation navigates to the sign-in screen; reset spends the gallery points
  and loads the limits again.
- `gallery_actions`: `GalleryActions`, the action sheet a long press on a
  gallery opens, held by `GalleryListModel` and `HistoryModel`
  (`long_pressed`, `actions_mut`, `View::actions`). `GalleryDetailModel`
  and `FavoritesModel` hold one for their downloads: the detail's download
  button and the favorites' selection go through `GalleryActions::download`. What is offered and the order of every
  step is decided by `ehviewer_domain::screen::common_operations`; the label of
  a new download and the favorite slot by `ehviewer_domain::entry_actions`.
  `Sheet` is the question being asked (`Actions`, `DownloadLabel`,
  `FavoriteSlot`, `ConfirmRemove`, `MoveLabel`) and `Notice` the message that follows.
  - The menu offers read; delete the download when the gallery is downloaded,
    else download; remove from the favorites when it is a favorite, else add;
    and move the download when it is downloaded. Its title is the gallery's
    title the Japanese-title setting selects.
  - Read records the visit and opens the reader at the stored page at once,
    on the gallery the row holds.
  - Download asks the platform for the notification permission first where
    `Downloads::asks_notifications` says it asks (the answer comes back through
    `GalleryActions::answered` under `PERMISSION_TAG` and the download goes on
    whatever it is), resumes the listed downloads, and starts the new ones
    together in the default label, in the default group or in the label
    picked, which is remembered as the default label or forgotten as the
    answer says.
  - Favorite applies the slot the settings decide or asks (`FavoriteSlot`,
    after loading the note of a cloud favorite, a note of at most
    `NOTE_LIMIT` characters); unfavorite removes it. A dismissed question says
    nothing.
  - Delete asks with the stored state of the box that deletes the files too
    and remembers it; move picks a label and does nothing when the download
    left the list.
- `image_search`: `ImageSearchModel` wraps `ehviewer_domain::screen::image_search`.
  The picker opens through `Effects` (`Request::PickImage`) and its answer
  comes back by ticket. The search reads the picked image's SHA-1 through
  `Searches::image_hash` and opens the list of the galleries the site finds for
  it as a `GalleryList` destination with that image hash. `Saved::ImageSearch`
  keeps the picked image.

- `gallery_detail`: `GalleryDetailModel` serves a gallery's detail destination. It
  shows the gallery the list gave until the page loads, then the page.
  - Loading follows `ehviewer_domain::screen::gallery_detail`: a cached page is
    shown and recorded in the history, otherwise the page is fetched, cached
    and recorded; a failed load records the listed gallery and shows its text,
    which a tap clears to load again. The event pane of a page is a notice.
  - The toolbar shares the link (and remembers it for the clipboard check),
    opens it in the browser, refreshes, clears the image cache after a
    confirmation, adds tags (a guest is asked to sign in first) and votes tags,
    and exports the finished download as an archive: the document picker opens
    through `Effects` and answers by tag, the archive is written to the picked
    document, and a failed export removes it.
  - The body follows `gallery_detail_body`: read navigates to the reader
    destination at the stored page, download downloads the gallery as the action
    sheet does (`View::actions`), the category, uploader and tag chips open a gallery list, the
    uploader filter is confirmed first, the information sheet and the rating
    dialog are typed `Dialog`s, and a rating updates the shown and cached page.
  - A link to a page (`at_page`; the `GalleryDetail` destination and the progress
    screen carry the page index) offers to read from it once a gallery shows.
  - Favorite changes of the host update the shown gallery. The favorite button
    follows `ehviewer_domain::entry_actions::favorite_entry` and
    `screen::common_operations`: the default slot decides, or a typed
    `Dialog::FavoriteSlot` asks (loading a cloud favorite's note first), and
    the result is a notice.
  - A download button on a downloaded gallery asks to remove the download
    (`Dialog::ConfirmRemoveDownload`, with a box to delete the files that
    starts as last time and is remembered); `confirm_remove` removes it.
  - The body previews the first two comments (`Loaded::comments`, when the
    setting shows them); a tap or a comment anchor opens the comments
    destination, a link to a page of the gallery opens the reader, any other
    link the screen of the application for it or the browser.
  - The torrent and archive buttons follow
    `ehviewer_domain::screen::gallery_transfers`. The torrent button lists the
    torrents (`Dialog::Torrents`); `torrent_chosen` opens the magnet link
    (`magnet_link`, with the gallery's tracker address) through
    `Request::OpenWith` and copies it when no application takes it. The
    archive button asks a guest to sign in, else lists the options
    (`Dialog::Archives`: the funds, then the regular and the H@H rows named as
    `display_rules::archive_options` says); `archive_chosen` requests the
    option. A download address opens as a zip through `Request::OpenWith` and
    the archive's name (`file_rules::archive_name`) is copied when an
    application took it, else the address is queued with the platform's
    download manager (`Request::QueueDownload`, stored as
    `file_rules::archive_public_path` says; a queue the platform refuses says
    the archive download failed); a request without an address only says the
    download started. With the archive metadata setting, the gallery's metadata
    file (`Transfers::write_archive_metadata`, with the detail page's tags)
    is written to its download directory once an application took the address
    or the download manager queued it. The lists are kept
    until the page is replaced; `Loaded::transferring` says which requests
    run.
  - Previews: the page gives the first preview page and the grid has a position
    for every preview of the gallery. `preview_shown` reads the preview pages
    of the position's window (`ehviewer_domain::preview_paging`), skipping
    pages already read or in flight, with at most as many reads at a time as
    the download thread setting says (read when the load starts). Each new
    preview goes to the disk cache when the aggressive preload setting is on
    (read when the page lands); that setting also warms the first page's
    previews when the page shows. `prefetch` names the previews around a shown
    one, 20 places for sprite previews and 6 otherwise. The grid has as many
    columns as the thumbnail columns setting says (`preview_columns`, at
    least one).
  - Tags: while the vote status setting is on (`shows_vote_status`), the
    solid tags are underlined and the account's votes show on their tags.
  - `Saved::GalleryDetail` keeps the text of a shown error.
- `gallery_comments`: `GalleryCommentsModel` serves the comments destination
  of a gallery whose page the cache holds. It follows
  `ehviewer_domain::screen::gallery_comments`: the reply button and the room
  below the list come from the account and the composer. The draft is text
  with styles (`ehviewer_domain::bbcode::StyledText`): the renderer's edits
  keep the styles on their characters, `format_draft` styles a selection
  bold, italic, underlined or struck through or makes it plain, and an edited
  comment loads with its styles. Sending posts the draft as `BBCode` (as an
  edit when a comment was loaded into it) and shows the comments the site
  answers with. A tapped
  comment offers copy, block (confirmed first), edit, the votes and the vote
  details (`ehviewer_domain::gallery_actions`); a vote reloads every comment and
  says what it did. The more button and a pull load every comment. An author
  lists their uploads, a link that anchors a listed comment scrolls to it
  (`take_scroll`), one to a page of the gallery navigates to the
  reader, and any other opens the screen of the application
  for it or the browser. The comments shown are written back to the cached
  page. `Saved::GalleryComments` keeps whether the composer is open.
- `progress`: `ProgressModel` serves the destination of a link to a gallery's
  page. It asks `Details::gallery_token` once, then pops itself and opens the
  gallery's detail destination, or shows the failure's text (a tap asks again)
  or `Problem::InvalidLink` for a link without gallery, token or page.
  `Saved::Progress` keeps the domain state, whose error survives a restart.
- `reader`: `ReaderModel` serves the reader destinations of a gallery
  (`Destination::Reader`: gallery, token and page, `-1` for where the reader
  stopped) and of an archive (`Destination::ReaderArchive`).
  - Opening goes through `Readers`. A locked archive shows
    `Dialog::Password`; an empty, a wrong and an unreadable password say why
    (`PasswordError`), and dismissing the dialog pops the screen
    (`ehviewer_domain::screen::reader`). The first pages show the navigation
    overlay for a new user or when the setting says so, and forget the new
    user.
  - `View` holds the body (opening, failure, locked, or `Reading` with every
    page's `PageStatus` and decoded image, the title, the mode, the slider
    value and direction, the bars, the overlay and its tap zones, the page
    number, the seekbar, the dimming of the custom brightness and the color
    overlay with its blend), the dialog, the message being shown and the
    settings. The page watchers wake the renderer when a requested page moves.
  - The viewer reports the page it shows (`page_shown`), which requests it and
    its preload window and, while the slider follows, moves the slider, records
    the page the loader continues from and hides the bars. A drag
    (`slider_to`) asks the viewer for the page (`take_moves`) and the slider
    ignores the viewer until `touch_released`. `tap`, `key` and `double_tap`
    follow `ehviewer_domain::reader_navigation`: the layout and the inversion
    come from the settings of the viewer kind, a step turns the page or, in
    a continuous mode, scrolls, a pan comes first when the page has room, and
    a tap in no zone toggles the bars. The volume keys need their setting and
    hidden bars.
  - `set` stores a `Setting` and applies its effect through `Effects`: the
    orientation, the screen kept on, the brightness, the system bars (shown
    with the app bars or when the reader is not fullscreen), the reading mode,
    the overlay when the tap layout of the reading mode or its inversion
    changes (by its own setting or by a new reading mode) and, when the border
    cropping changes, the decoder's new option and a decode of every page
    again. The settings sheet has the pages of `SettingsPage`; the color
    filter's page hides the bars.
  - A long tap opens `Dialog::Page`; `retry`, `share`, `copy`, `save` and
    `save_to` run `ehviewer_domain::screen::page_actions` through the effects
    (`insert_image`, `open_for_write`, `publish_image`, the storage permission
    and the document picker answered by tag) and queue their messages as
    `Notice`s.
  - Leaving the stack closes the loader, including one that opened but was
    not shown yet, hands its `ReadProgress` to
    `Readers::save_progress` and gives the orientation, the screen, the
    brightness and the bars back. `Saved::Reader` keeps the gallery and the
    page.

- `favorites`: `FavoritesModel` serves the favorites destination over the
  `Favorites` port. The title, the category sheet, the action buttons, the order
  of each action's effects and the paging of each kind of list are
  `ehviewer_domain::screen::favorites`'s; the batches are
  `ehviewer_domain::favorite_batch`'s.
  - Categories: the sheet lists the local favorites and, when signed in, every
    cloud favorite and the ten cloud categories with their names and counts
    (`SheetRow`). A pick loads the category, stores it as the one the screen
    opens with, shows the action buttons and closes the side sheet; a search
    loads the category with its keyword and, on the local favorites, narrows
    them on the device.
  - The search bar is a `search_bar::Bar`, local on the local favorites and of
    the site on the cloud: recorded searches that start with the text, then
    the tags of the last word; a submitted search collapses the bar, is
    recorded unless it is empty and applies as the keyword; a recorded search's
    delete button asks first (`Dialog::DeleteSearch`).
  - Paging: the local favorites page twenty at a time (`LOCAL_PAGE_SIZE`); a
    cloud category pages by the site's links through a `Navigation`, drops a
    gallery an earlier page of the load listed and stores the categories'
    names and counts each page shows. One load runs at a time, a pull waits for
    it, and `View` carries the body, the footer and the rows with their
    thumbnail requests and checked state.
  - Buttons: shuffle opens a random local favorite's detail screen, go to
    seeks a date after `Dialog::Date`, refresh and a pull load from the start,
    last page loads the oldest favorites; while anything is selected the
    buttons are select all, download, delete and move.
  - Selection follows `list_selection`: a long press selects, a tap selects or
    deselects while anything is selected and otherwise opens the detail
    screen; opening the search bar clears it. `open_reader` opens the reader at
    the stored page and records the visit.
  - Batches: download takes the selection and downloads it through
    `GalleryActions::download` (`View::actions`); delete takes the
    selection, asks (`Dialog::ConfirmDelete`) and runs the batch for the list's
    category; move asks where to (`Dialog::Move`: the local favorites and, when
    signed in, the ten cloud categories), takes the selection and runs the
    batch to the pick, which does nothing for the list's own category. The list
    reloads after a batch; a failure is a `Notice`.
  - `Saved::Favorites` keeps the category, the keyword, the cursors and the
    search field's text.
- `downloads`: `DownloadsModel` serves the downloads destination over the
  `Downloads` port.
  - The list: `FilterState` (the grouping, the group, the state and the
    keyword, saved) selects the downloads the host's library shows, in the
    library's order. While the host's list is not prepared the body is
    `Body::Restoring`. The manager's events keep the cards current: progress
    changes a card in place, any other event reads the list again, which
    includes the change a download's artists make, so the artist groups follow. A `Card`
    holds the gallery, its cover request, the title the Japanese-title setting
    selects, the state, a `Status` (not started, waiting, failed with the
    pages kept, finished with the pages and how far the gallery was read,
    preparing, or transferring with the pages and the speed as text from
    `byte_count`) and the `Button` that starts, stops or does nothing.
  - Selection and the action button follow
    `ehviewer_domain::screen::list_selection`: a long press selects, a tap
    selects or deselects while anything is selected and otherwise records the
    visit and navigates to the reader at the stored page; the
    menu offers the selection's actions or the list's own (shuffle, sort,
    state filter) and the drawer is locked while selecting. A tap on a cover
    navigates to the gallery's detail destination.
  - The queue: a card starts or stops its download; the menu starts all,
    stops all, starts the unfinished downloads from the end of the list and
    resets the reading progress after a confirmation; the selection starts,
    stops, is removed (`common_operations`: the box that deletes the files is
    remembered, the files go after the downloads) or moves to a label (row 0 is
    the default group). The sort menu stores the mode and the label grouping
    box, the state menu filters, and a failed command is a `Notice`.
  - Groups: `Sheet` lists the labels (or the artists, translated when
    translations are shown) with their counts, and the downloads without a
    group. A label is added or renamed after `label_rules::validate_name`
    checked the name against the default group's name, which the renderer gives
    as the text of its catalog string `default_download_label_name` with
    `set_reserved_label` because the language of that text is the platform's,
    deleted after a confirmation, and dragged into place; the default label of
    new downloads is chosen in a menu. The grouping menu switches between
    labels and artists.
  - The search bar is a local `search_bar::Bar` that offers the labels whose
    names hold what follows `label:` (a tapped one shows its group), then the
    recorded searches that start with the text and the tags of the last word;
    a submitted search collapses the bar, is recorded unless it is empty and
    filters the list as the keyword; a recorded search's delete button asks
    first (`Dialog::DeleteSearch`).

- `history`: `HistoryModel` serves the history destination over the
  `Histories` port. What a search, the clear button, the clearing and a swipe
  do is decided by `ehviewer_domain::screen::history`.
  - The list: the first page holds 60 galleries and each later page 20;
    `row_shown` reads the next page when a row within 20 of the end is shown,
    one read at a time, and a refresh supersedes it. The body is loading,
    failed (a retry reads again), empty (`EmptyHint`: no history, or no match
    for the keyword) or the rows. A `Row` holds the gallery with the name of
    its favorite category, its cover request and, when the settings show them,
    its page count and how far it was read. The host's favorite changes update
    the rows. A tap opens the gallery's detail destination and a long press
    opens the `gallery_actions` sheet.
  - The search bar is a `search_bar::Bar` for a local search: recorded searches that start with the text, then the tags of the
    last word; a tap completes the text, the delete button of a recorded
    search asks first, a submitted search is recorded unless it is empty,
    collapses the bar and applies as the keyword, and the list is read again
    after every search. The drawer swipe is off while the bar is expanded.
  - A swiped row leaves the history and the list is read again; the clear
    button asks first (`Dialog::ConfirmClear`); a failed read of a later page
    or a failed deletion is a `Notice`. `Saved::History` keeps the applied
    keyword.
- `settings`: the settings screens as typed rows. A `Row` has an `Id`, a
  `Summary` (a text key, the state of a switch, a number, the favorite slot or
  the build), whether it is enabled and a `Kind`: a page, an action, a piece of
  information, a link, a switch, a list choice, a slider (with the value shown
  for it) or the language list. `store` maps the rows that stand for a catalog
  setting to their controls and reads and writes them through `Configuration`;
  a slider snaps to its steps.
  - `SettingsModel` is the hub: each row navigates to its page.
  - `EhModel` holds the site (a change goes to
    `Configuration::set_gallery_site`), the account (the sign-out dialog with
    its identity cookies and the clearing of the restricted host's cookie), the
    favorite slot dialog over `eh_settings`, the news switch and its time
    (`request_news`) and the other EH switches. Its filter, user config and my
    tags rows navigate to the `Filter`, `UserConfig` and `MyTags` destinations.
  - `PrivacyModel` holds the screenshot, history and clipboard switches, the
    history clearing after a confirmation and the security row, which is enabled
    when the platform can authenticate. `Lock` wraps `security::State` for the
    navigator: it closes when the application resumes after the delay away,
    asks for authentication (`Request::Authenticate`) when its window gains
    focus, opens on the answer to that request and sends the application to
    the background (`Request::MoveTaskToBack`) when the authentication fails.
  - `AdvancedModel` holds the crash log switch, the language (`Request::SetAppLanguage`),
    the log dump, the database export and import (document pickers answered by
    tag), the favorites backup in rounds that wait between pages, the open-by-default
    action and the other switches; messages are queued as `Notice`s.
  - `DownloadModel` holds the download location (a document tree picked by
    ticket, the app directory, the default directory, the warning for a
    directory that is not empty and the storage permission of an old platform)
    and the other download options.
  - `AboutModel` shows the build, checks for a release and, once confirmed,
    backs up the database, downloads and installs it; its licenses row
    navigates to the `Licenses` destination.
  - `FilterModel` wraps `ehviewer_domain::screen::filter::State` over
    `Filters`. The view holds the groups by mode, the tip of an empty list, the
    add dialog with its refusal (`AddError`), the deletion to confirm (named by
    the filter's text), the help dialog and the animation setting. `submit_add`
    decides blankness, a flip and a deletion go through `Filters` by id, and a
    failed step is a `Notice`; a failed add keeps the dialog open.
  - `SitePageModel` serves the `MyTags` and `UserConfig` destinations: the
    site's own pages in the platform's `WebView` (`WebPages`), at the URL of
    the gallery site the setting names when the screen starts
    (`GallerySite::my_tags_url`, `user_config_url`). `place` shows the page,
    `back` goes through its history first, and the page's events give the
    loading state and failure. On the user config page the apply button runs the
    page's own apply control through `Surface::load_url` and leaves; the apply
    tip is its notice; leaving writes the cookies to persistent storage. Leaving
    the stack removes the `WebView`; a host without one leaves at once.
  - `LicensesModel` lists `Libraries` and opens a library's web page in the
    browser.

## Tests

The tests run on a paused tokio clock with a recording platform, scripted
models and a scripted session whose answers a test releases one by one: no
network, no real time. They cover the start rules, restoring usable and
unusable saved stacks, stack changes, the shell's effects, URL opening, platform answers by
ticket, cancellation on leaving and stale results, and the sign-in screens:
the form's checks, a running, accepted, superseded and failed sign-in, the
failure dialog, guest mode, the links, saved flags, redacted `Debug` output, the
page's events and cookie facts, the completion outcomes and the removal of
the `WebView`, and the list's loading and paging, query moves, dialogs and
title, pull, toplist pick and saved query, and the search: the bar's suggestions,
taps, submitted searches and deletions, the filter's options and page range
dialog, the quick search sheet (adding, duplicates, deleting, opening,
reordering) and the image search (picker answers by ticket, the fingerprint,
the list it opens, the saved image), and the detail screen: the load, the
cached page, failures and the saved error, refresh, the toolbar, tag votes,
the export through the picker, the offer to read from a linked page, favorite
changes, the favorite button, removing a download, the comments preview, the
body's buttons, chips, filter and rating, the torrent and archive lists (the
magnet link, the option rows and funds, the request and what opens), the
preview windows with
their concurrency limit, aggressive preloading and failures, and the progress
screen's token request, failure, retry and saved error, and the comments
screen: the composer, posting and editing, the comment actions, blocking, votes,
loading, links and the saved composer, the reader screen: opening and its
failure, the password dialog, the page states, the slider and viewer sync,
taps, keys and the double tap, the settings' effects and overlays, the
settings sheet, every page action, leaving, the saved page and the factory's
reader destinations, and the gallery action sheet: the menu, reading, the download's permission, labels and
defaults, the favorite slot and note, the removal and the move, and the history screen: the pages and their prefetch, the body states, the rows' page counts, progress and favorite names, favorite changes, searching and its stale answers, the search bar, swiping, clearing, failures and the saved keyword, and the downloads screen: the cards and their statuses,
the restoring list, events, selection, the queue commands, the removal and
move dialogs, sorting and filtering, the groups and labels, the default label,
the search suggestions and the saved filter, and the favorites screen: the
opening category, the local and cloud paging, keywords, the category sheet and
its pick, the cursors of the action buttons, a pull, the search bar, shuffle,
the selection, downloads, the delete and move batches with their dialogs and
failures, and the saved query, and the settings screens: the
rows and their snapping sliders, the hub's routes, the site, account, favorite
slot and news changes, the privacy switches and history clearing, the lock's
resume rules, the language, picker, backup and open-by-default flows, the
download location's picks, warnings and permission, and the release check, the
confirmation and the update steps, over a scripted `Configuration`, and the
filter page (loading, grouping, the add dialog's refusals, flips, the
confirmed deletion, failures), the site pages (the URL by site, the page's
events, back, apply, the flush on leaving, a host without a `WebView`) and
the licenses page.
