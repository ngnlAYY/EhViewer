# UI contract: the original EhViewer application

The UI of the Rust application follows the original EhViewer Android
application closely and looks good: the same screens, layout, components,
typography, colors, icons, wording, interactions and usage logic. Rendering
need not be pixel-identical. Compose components are used where they look and
behave like the original's Material 3 components.

## Acceptance

For every screen, record the original source anchors and compare the compact
and expanded layouts, locales and RTL, theme, wallpaper and AMOLED modes,
density and font scaling, insets and keyboard state with the original. Reuse
the original assets, wording and component and navigation order. Original
quirks are not fixed and no other reader shortcuts are added.

The reference is the original's Roborazzi screenshot baselines, read from
commit `11c2e80c3` through `tools/parity/tools/original.py`, and the original's
behaviour on a device. Screens are compared with them over idle, pressed,
focused, disabled, error, loading, empty, selected and modal states, motion,
scroll position and Back; visible differences are fixed or recorded here.
This application's own Roborazzi baselines are verified with no tolerance as
regression tests. Device checks cover CJK composition, paste, selection,
autofill, hardware input and TalkBack.

## Screenshot baselines and the shared components

`client/android/src/test/screenshots` holds the Roborazzi baselines of the Compose UI:
`theme/` (the dynamic color scheme, light, dark and black dark, typography and
shapes), `components/` (every shared component), `drawer/`, `icons/` and
`original_comparison/`. They render on the original's configuration: Robolectric
4.18.1 native graphics, Android 16, a 411x891 dp window at xhdpi, and are verified
with no tolerance. The original's baselines of equivalent components are screens
with their own data; the shared components are compared with them where a screen
shows one.

`OriginalBaselineTest` renders the search bar, the first list item and the
dialog frame in the places of the original's
`common_operations/compact_gallery_actions.png` (the history list under the
gallery actions dialog) and compares regions pixel by pixel:

| Region | Result |
| --- | --- |
| The scrim over the background below the dialog | Pixel-identical |
| The search bar: both caps, top and bottom strips, the menu icon and the title | Pixel-identical |
| The dialog frame: top and bottom strips, left and right margins | Pixel-identical |
| The list item's text column: title, uploader, stars, language, pages, the harmonized category chip and the posted date | Pixel-identical |

Not compared: the trailing icon of the search bar, the rows of the dialog (the
screen's content), the thumbnails and the dialog's top left corner, which lies
over the original's second list item. The dynamic color of this baseline and of
the test are the same Android 16 scheme, so the match also fixes the role mapping
of the Material 3 libraries in use.

The drawer (`drawer/light.png`, `drawer/dark.png`, the open sheet with the
header image above the entries) has no original baseline: commit `11c2e80c3`
has no screenshot test of the drawer. It follows the original's
`ModalDrawerSheet` in `ui/MainActivity.kt`: the `sadpanda_low_poly` image
from the original's `drawable-{mdpi,hdpi,xhdpi,xxhdpi}` files, full width,
`FillWidth` scale, 8 dp below, at the sheet's top edge under the status bar,
then the entries. `EhNavHostTest` checks that the header starts at the top of the sheet
and ends above the first entry.

`IconsTest` renders a part of the icons the components draw themselves
(`EhIcons`) beside Material's extended icons: those are pixel-identical.

No original baseline exists for the fast scroller, the app bar variants, the
rating input, the list states or the grid card alone, and the wallpaper-seed
scheme of Android 8.1 to 11 renders from the system's wallpaper colors, which
the baselines do not cover: their baselines are the Rust application's own, and
`ThemeSchemeTest` checks the scheme selection per Android level against
materialkolor's `dynamicColorScheme` and Material 3's baseline schemes.

The rows the original animates with `animateItem` while its "animate items"
setting is on animate the same way here (`itemAnimation`): the search bar's
suggestions, the search filter's category chips, the favorites' and the
downloads' cards, the comments and the label rows of the downloads' side sheet
and the quick search sheet, which a drag moves itself and which therefore only
fade in and out. The setting reaches the UI with the theme's settings, for
the history's rows and the filter settings too. As in the original, the suggestions and the category chips
start with an empty item, which keeps them at their start while rows are added
before the first one; the chips begin 16 dp from the edge, in line with the
filter's second row.

## Long names

Gallery titles run to 250 characters, and the names of uploaders, labels, quick
searches, favorite places and tags are the user's or the site's. The shared
components bound them; a text node that is cut still gives a screen reader the
whole text.

- Detail bar (`EhCollapsingTopAppBar`, Material's `TwoRowsTopAppBar`): two lines
  while expanded, as the original's `GalleryDetailScreen`, and one while
  collapsed, each with an ellipsis. A title of one line has Material's flexible
  medium bar's place; a second line makes the expanded bar higher. The whole
  title and the Japanese one are in the info sheet, which the facts card opens.
- Other bars (`BarTitle`): one line, in type down to 14 sp where the bar is too
  narrow, then an ellipsis. The reader's bar has two lines, as the original's.
- The gallery's action menu: two lines of the title above the actions, which
  scroll on a low window. The original shows the whole title.
- Questions and notices keep the whole name and scroll above the buttons; the
  removal question's check box stays in view below its message.
- Chips (category, uploader, tags, typed tags): one line. The original lets the
  uploader run out of its chip.
- List card: uploader and favorite name or note have one line together, each at
  least half of it where both are long. Download card: the status is whole and
  the uploader takes the rest. Comment: the commenter gives way to the time.
- Rows of lists to pick from, side sheets and search suggestions: two lines; a
  label's count follows its cut name, or goes below it where the row has no room
  for both. A row of a newer version has the posting date on its own line. The
  favorite button's name of a favorite has two lines of 144 dp.
- A notice that quotes a quick search's name quotes 40 characters of it.

`LongNamesTest` holds the bounds at 360 dp, also at font scale 2, and checks
that every catalog title of a bar fits it; the pictures are in
`screenshots/long_names`.

## Sign-in

- `rust/crates/ehviewer-signin/src/state` holds the sign-in reducer; its tests are
  `rust/crates/ehviewer-signin/tests/state.rs`. Rules: an active job blocks
  submit; username then password are checked for exact emptiness, without
  trimming; errors stay until the next submit reaches the field and the error
  icon replaces the visibility toggle; the password reveals the last typed
  character; submit shows focus, then the spinner, then the request; a failure
  hides the spinner and awaits confirmation while busy; an accepted or
  cancelled request keeps the spinner and an obsolete completion hides it;
  guest termination changes neither errors nor spinner; registration and
  WebView are not disabled by the busy state; local callback IDs never replace
  session tokens or store credentials.
- `client/shared/src/commonMain/kotlin/moe/tarsin/ehviewer/rust/ui/login/SignInScreen.kt`
  places the compact, medium and expanded containers.
- `rust/crates/ehviewer-screens/src/sign_in` and `src/web_view_sign_in` are the
  models of the two screens. Their tests port the cases of the original's
  `SignInControllerTest`, `WebViewSignInControllerTest` and
  `SessionControllerTest`, and `rust/crates/ehviewer-data/tests/services/session.rs`
  those of `SignInFlowParityTest`: the sign-in job states, the failure dialog,
  guest mode, the links, the page decisions and completion outcomes, the
  generation rules of the session and the four follow-up requests with the
  `ExHentai` probe.
- For a refused server certificate the dialog holds only the catalog's sentence,
  without the original's WebView hint: a session from the `WebView` does not
  change which chains the application accepts.

Source anchor: `app/src/main/kotlin/com/hippo/ehviewer/ui/login/SignInScreen.kt:77-379`.

### Compose sign-in screens

`SignInScreen` and `WebViewSignInScreen` (`shared/.../ui/login`) render the
snapshots of the handles of `apps/ehviewer::ffi` (flags, texts and dialog are
Rust's; the field text goes to Rust as typed). `SignInOriginalBaselineTest`
compares the Rust application's baselines in `client/android/src/test/screenshots/signin`
and `webviewsignin` with the original's `signin/*` and `webviewsignin/*` at the
original's configurations (Android 16, xhdpi, compact 411x891 dp and expanded
960x600 dp, light dynamic scheme), pixel by pixel over the logo, field, notice
and button bands of the compact window and over the whole expanded window. The
focus is cleared before each capture, as the original's capture does. The
states are set the way Rust sets them: the flags come from the snapshot, the
text is typed through the field.

| Original baseline | Result |
| --- | --- |
| `signin/compact_initial`, `compact_username_error`, `compact_password_error`, `compact_sticky_errors`, `compact_password_hidden`, `compact_password_hidden_again`, `compact_password_visible` | Pixel-identical |
| `signin/expanded_initial`, `expanded_sticky_errors`, `expanded_password_visible` | Pixel-identical |
| `webviewsignin/compact_attempt_begun`, `expanded_attempt_begun` | Pixel-identical; Robolectric draws no page, so both show the window the page fills |

The baselines the original lacks (the spinner and the failure dialog) are the
Rust application's own (`compact_busy`, `compact_failure_dialog`); the dialog
follows the original's `awaitConfirmationOrCancel` (title, text, one text
button). The sw600dp dimensions (24 dp keyline, 480 dp fields) follow the
window's smaller side, and the expanded layout the window's width of 840 dp
(the original's window size class), both read from the Compose window; the
original reads the qualifier of the configuration. The password field's
keyboard action is set to Done, which the library's default resolves to for a
single line field. Not compared: the real WebView page (the platform draws it
outside Compose), autofill, the IME, TalkBack and the reveal timing; see the
input gates below.

### Compose site pages

`SitePageScreen` (`shared/.../ui/settings`) shows my tags and the user
configuration page as the original's `MyTagsScreen` and `UConfigScreen` do: a
`Scaffold` with a `TopAppBar` (title, the back arrow `IconButton` with the
expressive shapes, on the configuration page the check mark `IconButton`), the
page below the bar with the scaffold's insets, and the apply tip as a snackbar.
The titles and the tip are Rust's (`my_tags`, `u_config`, `apply_tip`). The
original has no Roborazzi baseline for either page, so there is nothing to
compare pixel by pixel: the baselines in `client/android/src/test/screenshots/site_page`
(`compact_my_tags`, `compact_user_config`, `compact_user_config_tip`,
`expanded_user_config`) are the Rust application's own, and the comparison with
the original is of its source. Robolectric draws no page, so they show the bar
and the window the page fills. Not compared: the real page in the window, its
insets under the system bars and the IME, and the snackbar's motion on a device.

When the renderer process of a page ends, the page area stays empty, the check
mark leaves the bar and Back leaves the screen. The original has no handler for
it, so the application ends with the renderer.

## Gallery list

`GalleryListOriginalBaselineTest` compares the gallery list's baselines
(`client/android/src/test/screenshots/gallery_list`) with the original's
`gallery_list/compact_*.png` on the same Android level, window and density.
The baselines hold other galleries and texts, so only regions without gallery
content are compared pixel by pixel:

| Region | Original baseline | Result |
| --- | --- | --- |
| The search bar: top and bottom strips and the menu icon | `compact_list` | Pixel-identical |
| The bar's trailing icons (the quick search and the avatar) | `compact_list` | Same icons and places; the avatar shows the guest icon or the account picture |
| The first item's category chip | `compact_list` | Pixel-identical |
| The open action buttons: the bodies of the main, refresh and go-to buttons, which sit at the original's places in the original's order | `compact_fab` | Pixel-identical |
| The toplist side sheet: the title strip and the empty body | `compact_toplist_sheet` | Pixel-identical |
| The page dialog (an alert dialog with the title, the field and the single OK button): top strip, left and right margins, the bottom strip with its single button | `compact_go_to_page` | Pixel-identical |

Not compared: the thumbnails (the original's are gray boxes, these are gradients),
the gallery texts and ratings, the rows of the toplist sheet (their texts differ) and the page dialog's field (its text). The other
baselines of the screen (the grid mode, the dark theme, the refresh indicator,
the failed and empty lists, the action menu, the failed thumbnail) have no
original counterpart and are the Rust application's own; the original's
`compact_next_pages` and `compact_next_page_failed` (the loading and failed
footers, drawn by `Footer`) have no baseline here. The interactions (tap, long press, pull, scrolling that
reports the shown gallery and prefetches its neighbours, the hidden and open
buttons, the dialogs, the sheet and the notice) are Robolectric tests of
`GalleryListScreenTest`. The action buttons hide once a scroll moves the list
up by the touch slop and show again once it moves down by half of it, as the
original's; the favorites list does the same. They show again only 300 ms after
the list stops hiding them, as the original delays them, and a selection shows
them at once. An empty list shows the sad robot of `ErrorTip` and the first
load the wavy spinner, as the original's `GalleryList`; while a side sheet is
open the drawer takes no swipe, as the original's `gesturesEnabled`.

`rust/crates/ehviewer-screens/src/gallery_list` is the model of the gallery list
destinations. Its tests port the paging cases of `ListPagingTest` and
`ListPullTest` (page size 25, prefetch 20, numbered and linked loads, the pull
at the start and elsewhere) at commit `11c2e80c3`.

## Application root surfaces

The snackbar host, the startup dialogs and the shell's snackbars are compared
with `MainActivity.kt` of commit `11c2e80c3` (`SnackbarHost` in the root
`Scaffold`, `LocalSnackBarFabPadding`, `checkDownloadLocation`,
`checkAppLinkVerify`, `showNewVersion`, the metered-network and clipboard
effects). They were rendered with the Roborazzi rule over the home list on the
compact window and compared by eye; the original has no baseline of them.

- Snackbar host: the Material 3 snackbar at the bottom of the root scaffold,
  the text left, the action label in the inverse primary color and the dismiss
  cross at the right, as the original's metered-network and clipboard
  snackbars (`showSnackbar(message, actionLabel, true)`, indefinite). A
  snackbar over a screen that draws under the navigation bar keeps clear of
  it by the system bars' inset; the other screens use the scaffold's insets as
  the original does.
- Floating buttons: the gallery list's action buttons, the filter page's
  button, the comments' reply button and the image search button add the host's
  measured height, animated, to their bottom padding. The original's
  `FabLayout` does; its other buttons do not.
- Notices: every screen hands its notices to the root host (`LocalTip`),
  as the original's screens use the root `SnackbarHostState`; the reader's
  notices (saved, copied, cannot save) are the root's snackbars as
  `PageActions.kt`'s are. The gallery detail's offer to read from the linked
  page is a snackbar of the same host with the action and dismiss buttons
  (`LocalSnackbarOffer`); a snackbar of the shell dismisses it, which declines
  the offer.
- Assistant: the gallery detail provides the gallery's web page
  (`ProvideAssistContent`) as the original's `GalleryDetailScreen` does.
- Side sheets (the toplists, the quick searches, the favorites' and the
  downloads' groups): Back closes the open sheet, which follows a back gesture
  in progress, and a drag toward the end closes it past half its width or when
  quick, as the original's `ModalSideDrawer` does. The sheet opens from its
  bar button only: the original also opened it with a swipe from the end edge,
  which the system's back gesture takes on a phone with gesture navigation.
- App lock: while it covers the application an opaque surface lies over the
  drawer and the screens and takes their touches, and each time the window
  gains focus the biometric prompt opens, as the original's `SecurityScreen`
  at `zIndex(1f)` does; a failed prompt sends the task to the background.
  Focus cannot enter what the surface covers, and of the keys only Back, the
  keys that fall back to it, the volume keys and the media keys pass, so a
  keyboard or D-pad reaches nothing behind the lock; the original's surface
  stops touches only. Each resume asks whether the device can authenticate:
  without a screen lock or a biometric there is no lock, and a closed one
  opens. A query that fails or answers that the state is unknown or passing
  leaves the lock as it is, and at start the lock setting closes it.
- Shared text: a shared text that is no link of the site opens a search for
  its first 1,000 characters. The original searches for the whole text, which
  the saved state of the list cannot hold when the text is long.
- Download location dialog: the title "Warning", the text in the title-medium
  style and the single "Open settings" button, as `awaitConfirmationOrCancel`
  with `showCancelButton = false`.
- App links dialog: the title, the message in the title-medium style, 16 dp
  below it the "Don't show again" box without ripple, the cancel and the
  "Open settings" buttons.
- New version dialog: the title, the version in the headline-small style, 16 dp
  below it the changelog, scrolling, the cancel and the "Download" buttons.
- Remaining visible differences: none found in the structure; the dialog
  widths follow the Material 3 alert dialog of this build and a snackbar's
  motion is Material's, which only a device shows.

## Settings screens

`client/android/src/test/screenshots/{about,advanced,download,eh,filter,privacy}/`
hold 54 baselines named like the original's `app/src/test/screenshots` files
of commit `11c2e80c3`, rendered on the original's configuration (the window,
the dynamic light scheme, the preference theme, the two-second clock advance)
over view data that carries the original's fake data and en-US texts.
`SettingsOriginalBaselineTest` compares every pair pixel by pixel with no
tolerance and requires every one to be identical: the about, advanced,
download, EH, filter and privacy pages with their dialogs, menus, notices and
snackbars, on the compact and expanded windows. The hub and licenses pages have
no baseline.

Every dialog is a real dialog window: the add dialog and the sign-out dialog
hold state-based text fields (`TextFieldState`), which go idle on
Robolectric's native graphics; a value-based `OutlinedTextField` in a dialog
window never does (its `CoreTextField` measures again on every frame, with
the field disabled, read-only or unfocusable alike). The sign-out dialog is
secure, so it wraps its content at full width. The choice dialog is the
original's 280 dp frame over a fast-scroll list of checkable items, the busy
dialog its progress dialog, the dropdown menus highlight the selected entry
with the secondary container, sliders draw their stops only below the
original's tick count (`IntSlider`), and the number beside a slider rolls
like the original's (`RollingNumber`). The top bar's title is the stack
entry's title.

Not compared: a device rendering of these pages; see the input gates below.

## Gallery action dialogs

The dialogs of the long press are rendered with the fake data of the original's
`common_operations` baselines (`compact_*.png`, compared by eye) into
`client/android/src/test/screenshots/gallery_list`:

| Dialog | Original baseline | Result |
| --- | --- | --- |
| The action menu: the title in `titleMedium` at 16 dp over rows that are list items with `titleMedium` text and icons in the alert dialog's icon color, in a lazy column with a sticky title | `compact_gallery_actions`, `compact_downloaded_actions` | Same layout, spacing, icons and typography; the title has no line limit |
| The favourite chooser: the title over a circle of the places around the note field (the removal row with the broken heart, the local favorites and the cloud categories, the chosen one filled), the field's byte counter and clear button, turning with a drag and a fling | `compact_favourite_chooser`, `compact_cloud_favourite_chooser` | Same positions of every place and the field; the texts differ by the fake data |
| The label chooser with the remember box | `compact_label_chooser` | Same title, rows and box |
| The move chooser | `compact_move_label` | Same title and rows |
| The removal question with its title, the message and the delete-files box | `compact_remove_download` | Same layout; the box starts unchecked here |

The action buttons close with system Back (Rust's list model decides, the
shell's `back_enabled` follows) and the buttons fold with the predictive
gesture's progress as the original's `FabLayout` does; a tap anywhere outside
the open buttons closes them too, except while a selection of the favorites or
the downloads pins them open, as the original's `autoCancel`; the page dialog's field
is a state-based text field. The interactions are Robolectric tests of
`GalleryListScreenTest`; the predictive animation on a device is not compared.

The search bar, the avatar with the image limits and the image search are
compared with the original's `search_bar`, `avatar` and `imagesearch`
baselines by eye on the same window and density:

| Screen | Original baseline | Result |
| --- | --- | --- |
| The expanded search with the history rows | `search_bar/compact_recent_searches` | Same bar, back arrow, hint, image search icon, divider, rows and delete icons; this application adds the category chips and the filter chips of the list search above the history |
| The image limits dialog (counted) | `avatar/compact_limits_counted` | Same title, meter, texts, funds and reset button; the meter is a wavy indicator and the button is rounded here |
| The image search screen | `imagesearch/compact_initial`, `compact_search_without_image` | Same card, button, search button and snackbar; the title bar belongs to the shell here and has a back arrow, which the original's lacks |
| The bar's scroll offset | none | The bar leaves the screen while the list scrolls down and returns while it scrolls up, as the original's `searchBarOffsetY` |

The other baselines of the three directories (the picked and deleted states,
the guest and signed-in avatar, the other limit states) are covered by the
interactions of `ListSearchTest`, `AccountButtonTest` and `ImageSearchTest`
and were not compared image by image.

## Gallery detail, comments and progress

`ProgressOriginalBaselineTest` compares every baseline of
`client/android/src/test/screenshots/progress` with the original's `progress`
baseline of the same name: all five are pixel-identical. The original's other
four (`compact_invalid_page`, `compact_invalid_token`,
`compact_invalid_retried`, `compact_failed_retried`) are byte-identical to
`compact_invalid_gid` or `compact_loading`, so all nine states look as the
original's.

The detail and comments baselines (`gallery_detail`, `gallery_detail_body`,
`gallery_comments`) were compared with the original's by eye on the same Android
level, window and density:

| Original baseline | Result |
| --- | --- |
| `gallery_detail/compact_detail`, `compact_read_from` | Same bar, title, info card, buttons, action row, stars, rating text, tag chips, comment card and snackbar at the same places (within two pixels). Visible differences: the thumbnail and previews are gradients (the original's are gray boxes), and the info card's outline is a little stronger here. The fixture holds one more tag. A weak tag fades its text and keeps its chip, as the original's does; with the vote status setting on, a solid tag is underlined and a voted one carries its `+1` or `-1` in the error color at its top end. |
| `gallery_detail/compact_overflow` | Same menu rows and place; the text of the fourth row comes from the catalog ("Open in other app", the original's "Open with other app"), so the menu is narrower. |
| `gallery_detail_body/compact_rate_dialog` | Same title, rating text, stars and buttons; the dialog keeps the Material side margins where the original's spans the window width, and the fixture rates GREAT where the original's says AMAZING. |
| `gallery_comments/compact_comments` | Same bar, cards, styled runs, links, vote scores, last-edited line and reply button; card heights are within one pixel per card and the "Last edited" line is slightly larger here. A comment's image shows inside the text at the size the original's `CoilImageGetter` gives it (the source size fitted into the target size of its name, or 200 × 300 pixels), stretched over that box, and opens the link around it; the fixtures hold no image. |
| `gallery_detail/compact_download_first` | Same message and a single OK button at the same places. |
| `gallery_detail/expanded_detail`, `expanded_overflow`, `compact_add_tag`, `compact_clear_cache`, `compact_link_error`, `compact_load_error`, `gallery_detail_body/*` other than the rate dialog, `gallery_comments/compact_*` other than the list | Not compared one by one; they share the components compared above. |

The comment composer springs open from the bottom of the screen and shrinks back
into it with rounded corners, following a back gesture in progress as the
original's does; Back closes it and stays on the comments. Its draft shows bold,
italic, underlined and struck-through text, and the text menu of a selection
offers those formats and plain text next to cut, copy, paste and select all, as
the original's `addBBCodeTextContextMenuItems` did; the original's link entry
changed nothing and is left out. An edited comment loads with its styles
(`compact_editing` shows its underline), those a span's `text-decoration`
declares too. A post that succeeds empties the draft unless it changed since it
was sent, so text typed or a comment loaded meanwhile stays.

A preview that failed to load loads again on a long press. A tag opens its
actions in a dialog of rows, and the newer versions show as a centered line in
a clear card that opens a dialog of the versions, as the original's
`GalleryDetailContent` does (`compact_newer_versions`).

A detail screen a row opened keeps that row in its saved state, so after the
process is killed it shows the header while the page loads again and above a
saved error, as the original's `GalleryInfoArgs` do; the header shows the
gallery as the screen last showed it, where the original shows the row as it
was tapped. A link and a picked newer version name only the gallery and its
token. The original shows no header for them until their page loads; here they
show one when the application holds the gallery's summary from a list or the
history of this process (the 25 last), and the screen keeps it after a restart
as a row's screen does.

The interactions run as Robolectric tests of `GalleryDetailScreenTest`,
`GalleryDetailDialogsTest` and `GalleryCommentsScreenTest`.

## Reader

The reader's baselines (`client/android/src/test/screenshots/{reader,page_actions}`)
are compared by eye with the original's `reader/compact_*.png` and
`page_actions/compact_*.png` (commit 11c2e80c3) on the same window and density:

| Baseline | Result |
| --- | --- |
| `pages` / `compact_pages` | Same page, black bands, page indicator; identical to the eye |
| `tap_shows_bars` / `compact_tap_shows_bars` | Same bar, title, slider with its ticks and page numbers, bottom action row; identical to the eye |
| `new_user_overlay` / `compact_new_user_overlay` | Same nine zones, labels with outline and colors; identical to the eye |
| `page_sheet` / `compact_page_sheet` | Same dimmed page, sheet, icons and rows; identical to the eye |
| `saved` / `compact_saved` | Same snackbar position and text; identical to the eye |
| `password`, `password_empty` / `compact_password` | Same dialog, field and button; the area outside the dialog is black here and the original's scrim shows a gray page |
| `password_wrong` / `compact_password_wrong` | Same dialog and error styling; the original's field holds the typed text under a floating label and says "Password Wrong", this one shows its placeholder and the catalog's "Password is wrong" |
| `missing_archive` / `compact_missing_archive` | Same centered error text in the error color; the text has horizontal padding here and names another path |

The other baselines (the webtoon viewer, the settings sheet's pages, the
overlay blends, the failed and loading pages, left-to-right bars) have no
original counterpart. Not compared: the real page in the window, its insets under the
system bars and the IME, and the zoom and pan feel on a device.

A large still page is kept with the pixels the viewer draws at rest, where the
original draws the decoded page at every zoom. A page drawn wider than those
pixels gets every pixel once it has rested for 150 ms, without a transition,
and keeps them while it is the pager's page or until it leaves the column's
screen; at most two pages of the column hold them, those that cover most of the
zoomed screen. Its zoom, place and size do not change with them. Not compared:
how this looks while zooming on a device.

A waiting page shows its spinner 150 ms after it is first on the screen, not
after the viewer composed it ahead. The download ring shows at once, and a page
that has all its bytes and is being decoded waits like any other.

While the gallery downloads, showing a failed page or retrying it fetches the
page again, as does refreshing or reloading the original of a stored page, and
the fetch can spend image quota. The original's `SpiderQueen.request` starts no
fetch in download mode: it only resets the page, which stays waiting, and the
gallery does not finish while a page is reset.

A free download worker goes to a retry the user asked for, then to the page on
screen and the pages around it in the direction of reading, as far as the
preload setting reaches, then to the other pages in the order they were queued,
also while the gallery downloads. A transfer that runs is not cancelled for
another page. A stored page is shown without waiting for a worker.

A page stored in a download directory replaces the page's file of another
extension, which a reload of the original can bring. A file that cannot be
deleted stays until a later store of the page removes it, and of the two the
one whose name sorts first is shown meanwhile. The original's
`SpiderDen` deletes only a file of the same name: both files stay, and the
earlier image can go on being shown and archived.

A page stored in a download directory drops the page's read-cache entry, so
the reader, Save and the extension give the stored image. The original's
`SpiderDen` keeps the entry and reads it first when reading, saving and naming
the extension, so it can go on showing and saving the earlier image.

Switching between the pager and the webtoon keeps the bars as they were: as in
the original's `SliderPagerDoubleSync`, the page the new viewer lands on is not
a page turn, so it neither hides the bars nor moves the slider.

While the slider is dragged, each page it passes ticks as the original's
`ChapterNavigator` does (while the slider shows its ticks).

The mouse wheel turns the pager's pages as the original's `GalleryPager`
does: down to the next page, up to the previous one, with the page transition
setting; the continuous modes scroll with it as lists do.

An animated GIF or WebP page plays as the original's animated drawables do:
each frame for its own time, as many times as the file says and then resting
on its last frame, or forever when the file loops. A WebP frame of no duration
shows for 100 ms, as a GIF frame of 10 ms or less does. It plays only while
some of its page is on screen, where the original's needs half of it, so it
starts when first seen. A frame after the first that cannot be decoded ends
that play there. Not compared: the playback on a device.

The pages of a local archive are ordered by natural order over the name bytes
the archive stores, so the folders of names that are not UTF-8 stay apart. The
AppleDouble files macOS adds (below `__MACOSX`, or named `._*`) are not pages.

Below Android 9 the color filter offers the default, multiply and screen blends,
as the original's list does. A stored overlay, lighten or darken blend is shown
and drawn as the default there, and the stored value stays.

A solid RAR 5 or 7 archive whose decoding would keep more than 256 MiB of
history (the smaller of its declared dictionary and the bytes decoded in the
solid stream) reads up to that point; a page past it shows "RAR dictionary
exceeds the supported size limit". The password check decodes only up to one
encrypted member, so an encrypted such archive shows that text instead of
unlocking only when the bound is passed on the way to it. The original has no
bound and decodes these, at the risk of running out of memory.

A RAR member that is a link (a symbolic or hard link, a junction or a RAR 5
file copy) is not a page, whatever its name, as in ZIP and TAR, and the pages
after it show their own images. The original lists a link with an image name.
In RAR 5 one that declares no size fails the whole archive as an empty image,
and a page at or after a link shows a later member's image or an error; a
RAR 4 Unix symbolic link shows the path it points at as the image.

A 7z Unix symbolic link, as 7-Zip's `-snl` stores one, is not a page either.
The original lists one with an image name and shows the path it points at as
the image.

`rust/crates/ehviewer-screens/src/reader` is the model of the reader. Its tests
follow `ReaderScreen.kt`, `ReaderScreenState.kt`, `SliderPagerDoubleSync.kt`,
`KeyEventHandler.kt`, `PageActionsState.kt`, `Utils.kt` and the settings
pages at commit `11c2e80c3`: the first pages and the navigation overlay, the
archive password dialog, the slider and pager sync, the volume keys, the
window effects of the orientation and the brightness, the color overlay
modes and every page action with its messages.

The original ties the reader's window settings to the composition, so another
destination over the reader takes them away. Here the navigator tells the
reader it is covered: it gives back the orientation, the screen kept on, the
brightness and the system bars, and applies them when it is on top again. The
app bars keep the state they had, where the original's start hidden.

## Downloads

The original has no Roborazzi baseline of the downloads list: its `download/`
baselines are the download settings screen, compared under the settings
screens. The screen is compared by reading `ui/screen/DownloadsScreen.kt`,
`ui/main/DownloadCard.kt` and `ui/screen/GalleryHolder.kt` at commit
`11c2e80c3` against renders of this screen with fake downloads in every
state, and its dialogs with the original's `common_operations` baselines by
eye on the same window and density:

| Screen | Original | Result |
| --- | --- | --- |
| The move dialog | `common_operations/compact_move_label` | Same frame, title, rows and spacing |
| The removal question | `common_operations/compact_remove_download` | Same frame, title, message, box and buttons; the message counts the selected downloads |
| The card | `DownloadCard`: cover, title, uploader and state or progress, rating, category chip, button | Same layout and styles; the progress is a wavy indicator with the counts and the speed above it, the preparing state a wavy indeterminate one |
| The selection | `CheckableItem` | A selected card takes the hover state layer and a check mark at its top end; the button and the cover turn into plain pictures |
| The grid | `GalleryInfoGridItem` | Same cover with the page badge (`read/pages` once read) and the favorite mark; the badge has no language |
| The action button | `FabLayout` | Shuffle, sort and filter; the selection pins the button open with select all, start, stop, remove and move; the button shows again 300 ms after a scroll up, as the original delays it |
| The side sheet | `ProvideSideSheetContent` | The bar with the add, default label and grouping buttons, the rows with counts, the edit and drag buttons, the swipe to delete and the selected row's color; the title stays on one line beside three buttons on a phone and is cut with an ellipsis where the original wraps it |
| The dialogs | `awaitSelectItemWithCheckBox`, `awaitSingleChoice`, `awaitSelectItem`, `awaitInputText` | The sort dialog with its box, the state dialog with radio buttons, the checked choice lists and the name dialog with its info icon and supporting text |
| The expanded search bar | `SearchBarScreen` with the `DownloadLabelSuggestion` provider | The labels `label:` asks for (`label:name`, a tap shows the group), then the recorded searches with their delete buttons and the tags of the last word; a search is recorded |

The drag of a label row and the swipe to delete are the quick search sheet's
(`RowDrag`, `Swipeable`); the cards, the grid and the sheet follow the
original's list margins and intervals.

A download can be updated to another page count under the same gallery id; the
original has no such action, and its button always asks to remove a listed
gallery. A download keeps the page count it was last asked for, or that its last
run resolved: once it is known, history visits, local favorites and reader opens
leave it, and its card and its history and local favorite rows show it. A backup
import gives a download it adds the backup's count, also over such a row. After
the download is removed, those rows keep its count until the gallery is visited
or saved again. The detail page's download button reads "Update" while
the loaded page counts differently and the download is finished, failed or not
started. A tap has no question of its own (it goes through the gallery action
sheet's download, with its notification permission and added notice): it stores
the loaded count and queues the download, which keeps its label. While the
button reads "Update" it does not offer removal; the Downloads screen and the
long press menu of the lists do.

The run keeps the page files it has, by page number and without comparing
them, so a change that leaves the count equal is not noticed and a page that
moved keeps its old image. It fetches the pages that have no file. Where the
stored metadata counts differently it first reads the first preview page, and
the count the site gives there is the one the download takes. Page files past
the count are deleted when the run ends with every page stored. A CBZ download
first unpacks the pages of its archive below the new count into the directory
and archives again when all pages are there, also with the CBZ setting off.
While such a run is stopped, failed or unfinished, the card shows the new count
with the old archive kept beside the page files, and the reader opens that
archive, as the original's reader opens an archive before anything else.

A gallery already in Downloads is offered removal, not download, by the long
press menu of the lists. The download of a selection of favorites queues it
again like its other galleries, without asking: it takes the page count the
favorite row lists, if it lists one (a local favorite lists the download's own),
so a finished download listed with another count is updated. The original's
`startRangeDownload` queues it and keeps its count.

## Favorites

The favorites screen is rendered with the fake data of the original's
`favorites` baselines (`compact_*.png`, 20 images) on the same Android level,
window and density, and compared by eye. The thumbnails are gradients here and
gray boxes there; the avatar shows the guest icon or the account picture.

| Screen | Original baseline | Result |
| --- | --- | --- |
| The local list with the search bar, the folder button and the avatar | `compact_local`, `compact_search_bar_closed`, `compact_searched` | Same bar, cards, spacing, typography, rating, badge and times |
| The open action buttons (shuffle, go to, refresh, last page) | `compact_local_fab`, `compact_cloud_fab` | Same icons, order and places; the local favorites add the check for [newer versions](#newer-gallery-versions) nearest the main button |
| A selected favorite with the select-all, download, delete and move buttons | `compact_selected`, `compact_all_selected`, `compact_selection_closed` | Same hovered card, check mark in the corner and pinned buttons |
| The category sheet | `compact_sheet`, `compact_sheet_signed_out`, `compact_category`, `expanded_sheet` | Same title, rows, counts, selected row and blur; the sheet is at most 360 dp wide as the original's on the expanded window |
| The delete question | `compact_delete_confirm` | Pixel-identical frame, title, message and buttons |
| The move question | `compact_move_signed_in`, `compact_move_signed_out` | Same title and rows (the local favorites and the cloud categories) |
| The empty list | `compact_local_empty` | Same centered tip and text; the icon is the sad robot of `ErrorTip`, as the original's |
| The failed next page | `compact_cloud_next_page_failed` | Same message and retry button after the last favorite |
| The loaded pages | `compact_local_pages`, `compact_cloud`, `compact_cloud_next_pages` | Same list; the paging is Rust's |

In the list with details a favorite shows its note in italics where the gallery
list shows the favorite mark and the upright name of its slot; the thumbnail
mode shows no favorite mark. While the "animate items" setting is on, the cards
fade in, move and fade out as the original's `animateItem` rows do. The select-all, download, delete and move
actions, the selection that follows a long press and a tap, the category pick,
the search, Back and the date jump are decided by Rust
(`ehviewer_screens::favorites`). The expanded search bar suggests the recorded
searches and the tags of the last word as the gallery list's does, a search of
the device on the local favorites and of the site on the cloud, records each
search and asks before a recorded search is deleted. The download of the selection, like the detail's download
button, goes through the gallery action sheet's download: the notification
permission, one label question for the new downloads with the box that keeps
the pick as the default, and the added notice.

## History

The history screen is rendered with the fake data of the original's
`HistoryScreenScreenshotTest` (three galleries, thumbnails drawn as gradients
instead of gray boxes) and compared by eye with the original's `history/*.png`
on the same window and density:

| Scene | Original baseline | Result |
| --- | --- | --- |
| The visited galleries, newest first | `compact_history` | Same bar, card positions and heights, spacing, typography, ratings, chips and texts |
| The same on a tablet | `expanded_history` | Same layout; the 20 dp side margin of a window 600 dp wide is the original's `gallery_list_margin_h` |
| Nothing viewed yet, and after clearing | `compact_empty`, `compact_cleared` | Same book icon with the clock at 120 dp in the primary color, the text in `headlineMedium` at the margin |
| No match for the keyword | `compact_search_no_match` | Same screen with the list's no-hit text |
| The clearing question | `compact_clear_confirmation` | Same alert dialog, text and buttons |
| A match for the keyword | `compact_search_match` | Same bar with the keyword as its title and one card |
| A swipe deleted the first gallery | `compact_swipe_deleted` | Same list without the card |

The remaining visible differences are the thumbnails (gradients here) and the
dimmed uploader of a disowned gallery, which the original's fake data does not
set. The bar also has the check for [newer versions](#newer-gallery-versions)
before the clear button. The side margin of the gallery list and of the history is the original's
dimension: 12 dp, 20 dp from a smallest width of 600 dp and 76 dp from 720 dp in
landscape. The interactions (tap, long press, swipe, the search, the paging) are
Rust's model tests of `ehviewer-screens::history`.

## Newer gallery versions

An uploader's update is another gallery on the site, with its own identifier.
The original treats the two as unrelated; this application does the following,
which the original does not.

A card of Downloads, History or the local favorites whose gallery is known to
have a newer version carries an arrow in a circle in the primary color, which a
screen reader names "A newer version is available": as a badge at the top start
of a list card's thumbnail and as a badge at the bottom start of a grid card.
On a download list card a small tonal pill with that arrow stands before the
button instead: "Update available", then "Incremental update" or "Full
download" once judged. A tap on it opens the update dialog, except while cards
select. The pill is as high as a touch target, inside the row of the button,
with its label in up to two lines; a card whose bottom row has no room for the
whole label, as in a window of 360 dp or with a large font, carries it at the
bottom of the cover, 4 dp from both sides at least and in up to three lines,
and where the label does not fit there either, the arrow alone, which then says
the label. A download whose newer version is downloaded too shows neither mark
nor pill. Nothing of a card moves for any of them. The gallery lists and the
cloud favorites show none. History and the local favorites of the original have
the same cards without it.

What is known comes from the metadata answers that fill the lists, from the
detail pages that load, from a check the user asks for and from the Downloads
screen's own check: when it opens 24 hours or more after the last complete one,
it checks every download, without a strip or a notice. The menu's check during
it shows that one. The check the user asks for is the last item of the
Downloads menu (the downloads shown, after the label and the filter), a button
of the history's bar (every gallery of the history, loaded or not) and an action
button of the local favorites (every local favorite). It asks about 25 galleries
per request, four requests and then a pause of 5 s, a pace that all running
checks share. A strip at the bottom, beside the action buttons, shows how far it
came and cancels it, and the end of the list scrolls above it; leaving the
screen cancels it too, while a screen opened above leaves it running. The first
failed request ends it. At the end a notice says how many newer versions were
found among the galleries checked, or why the check failed. A gallery the site
refuses to describe, such as for a wrong token, is not among the checked. What
the check learned stays after a failure or a cancel.

Picking a newer version on a detail page records that the one succeeds the
other; the earlier versions of a gallery are the ones so followed and the ones
known to be replaced by it. The newer version's detail page then takes over the
reading position of the nearest earlier version that has one, when it has none
itself; page numbers are copied, held within the newer page count, although the
versions may not number their pages alike. A download of that one gallery, when
it is not listed yet, takes the label of the nearest earlier version's
download, while that label exists, without asking, also with the label setting
"ask every time", and leaves the setting alone. Once it has started, a question
asks whether to delete that earlier download and its files after the newer one
has finished, with "Keep" beside it; a tap outside or Back stores no answer.
The earlier download is deleted only once the newer one has finished, also
after a restart, and is kept when the newer one fails or leaves the list first;
removing the earlier download withdraws the wish. Several galleries at once and
a newer version already in Downloads take no label and ask nothing.

A download of a newer version does not fetch the pages that the downloads of
its earlier versions already hold, also when their numbers moved: a page is
copied when its page token is the same, from the page file or from the archive.
With original images wanted, only a stored original is taken. The earlier
downloads are only read, and a page that cannot be copied is fetched.

While Downloads shows as a list, the marked downloads are judged one after the
other: whether the newer version has a page the earlier downloads hold. A
download that waits or runs is judged once it has stopped, also when a filter
hides it while it runs, and a failure leaves "Update available". After a failure
of the site or the connection no further card is judged while the screen is
open. Leaving the screen stops it.

A detail page shows a newer version the application knows of even when the page
does not list it, as "Newest version" at the end of the versions. When the
gallery is downloaded and its newest version is not, a card with the verdict and
an "Update" button stands in place of the line of newer versions; a tap
elsewhere on it opens the versions. The page of a gallery that is not
downloaded while an earlier version is shows the card too, judged with the
page's own preview tokens first. A verdict gives page counts only when every
page was compared.

The update dialog of both screens reads the newer version, taking a still newer
one when there is one, and compares every page, which Cancel stops. It says how
many pages are kept and how many downloaded, or why all are, and still offers
the update when only the comparison failed. A box, "Delete the earlier version
once this one has finished", starts as last answered. Confirming records that
the newer version succeeds the earlier one and starts its download as the
download button does; once it has started, the box's answer is stored, and no
question follows. A download that does not start stores none.

The pill and the card are tonal Material surfaces; both, the card's button and
the dialog's box have a name and a role to a screen reader, and the line of
newer versions is one button named by its text. The verdict of the card and of
the dialog is a live region, which announces it when it arrives, and is a
running progress while the check runs. The verdict of a pill is not announced.
The Robolectric tests `UpdateScreensTest` hold these, with baselines in
`screenshots/update` for both themes, both layout directions, narrow windows,
large fonts and Japanese and Chinese labels.

What is known is kept in a file of its own outside the database and its export:
the box's last answer, the time of the last complete automatic check,
at most 4096 replaced galleries, 512 stored wishes, and 512 links besides those
a wish names. The oldest replaced gallery and the oldest link without a wish go
first, and a wish that does not fit is refused. A mark that was dropped returns
with the next answer about its gallery.

## Android input gates

The Compose text fields and the platform input stack close these on a device:

- The password field is the library control the original uses
  (`OutlinedSecureTextField`, last typed character revealed); its reveal
  timing, blur, selection, paste and secure clipboard behaviour are the
  library's and are unchecked on a device. Never log real input.
- Username and password autofill needs the platform's autofill structure and
  TalkBack's focus order.
- Mixed-direction caret behaviour and the system font fallback are open.
- The surface size must be reconciled with the effective bars and IME exactly
  once.

Required device tests: CJK preedit, commit and cancel; emoji and UTF-16
selections; Next, Done and hardware Enter; secure reveal at 1499 and 1501 ms
and with show-password disabled; clipboard entry points; autofill with
TalkBack; font scale, CJK and mixed-direction caret; bars, cutout, gesture
navigation, IME animation and rotation.

## Screen and interaction map

Paths prefixed `ui/` are under `app/src/main/kotlin/com/hippo/ehviewer/` at
commit `11c2e80c3`. The table lists the original sources each screen is
compared with.

| Original anchors | Preserve / characterize |
| --- | --- |
| `ui/MainActivity.kt:183–270,283–402,409–528` | Drawer item/order, signed-out/configured/offline startup, restored stack, intent/notification/clipboard dedupe, window−56dp drawer width, blur 0→10, swipe and side-sheet collision, inset/back precedence. Modelled by `ehviewer_screen_rules::shell` (`State`, `back`, `clipboard`, `intent`, `snackbar`); of `core/ui/.../{WindowSizeClass,SnackBarPadding,SystemUiController}.kt`, the snackbar padding is `State::view`'s and the bars' effects are `ehviewer_domain::system_bars` |
| `ui/screen/MainNav.kt:17–43` | List URL → detail URL → reader-page route precedence; typed args and page index. Modelled by `ehviewer_domain::destination` (`url_destination`, the `Links` trait the site parsers implement) |
| `ui/screen/SearchBarScreen.kt:164–345` | Suggestions/history/tag insertion, submit normalization, delete confirmation, clear versus image search, expanded Back/drawer distinction, IME Search and non-touch focus escape |
| `ui/screen/GalleryListScreen.kt:214–391,480–624` | Tap detail, long-press gallery actions, list/grid, quick-search sheet/swipe cancel, category/language/advanced filters, refresh/range, date versus Toplist 1..200, Whatshot control exclusions |
| `ui/screen/GalleryDetailContent.kt:195–407,460–810,915–928`; `GalleryDetailScreen.kt:190–330` | Read resume 1-based label, partial/offline state, download/remove confirmation, disabled chips, previews in the thumbnail-columns setting's columns, tags/copy/votes, ratings min .5, comments/favorites/new version, archive/torrent/browser/SAF/share failure feedback |
| `ui/screen/FavoritesScreen.kt:233–374`; `HistoryScreen.kt:111–162` | Local/remote categories and mutations, selection Back, batch actions, history clear confirmation, swipe delete and gallery action menus |
| `ui/screen/DownloadsScreen.kt:266–483,550–830` | List card → history+reader, thumbnail → detail, list long-press → selection, grid long-press → detail; labels/sheets, queues/start/stop, progress reset confirmation, selection FAB and sort/filter/scroll restore |
| `ui/settings/SettingsScreen.kt:35–80`; `EhScreen.kt:128–298` | Preference groups/routes, original defaults, conditional visibility/summaries, immediate theme/list effects; Filter/MyTags/UConfig need deeper fixtures |
| `ui/settings/DownloadScreen.kt:141–430` | SAF location/reset/cancel, originals/CBZ/metadata/concurrency/preload, recovery consent/progress/candidates and stalled/failure feedback |
| `ui/settings/PrivacyScreen.kt:46–78`; `AdvancedScreen.kt:131–326`; `AboutScreen.kt:79–130` | Secure screen/unlock/history, logs/cache/language/network, backup import/export/cancel, OS/default links, update/license flows |
| `ui/reader/ReaderScreen.kt:198–415` | Toolbar initially hidden, loader/window/orientation lifecycle, volume only when bars hidden, first-use overlay release, page long-press sheets, color-tab scrim/brightness restore, page indicator |
| `ui/reader/GalleryPager.kt:48–126`; `eu/kanade/tachiyomi/ui/reader/viewer/ViewerNavigation.kt:16–50` | Separate pager/webtoon navigation/invert modes, normalized tap zones and outside→MENU, mouse wheel conflation; exact geometry fixtures still needed |
| `ui/reader/PagerViewer.kt:75–271`; `DoubleTapZoom.kt:8–23`; `Utils.kt:45–120` | RTL XOR locale direction, horizontal/vertical swipe, zoom 1..5, smart/fit/crop/start position, delayed landscape fit, pan-before-page threshold, double-tap centroid/reset, first/last boundary and animation preference |
| `ui/reader/WebtoonViewer.kt:43–98`; `Utils.kt:104–120`; `SliderPagerDoubleSync.kt:25–78` | Whole-list zoom 1..3, side padding, continuous 15dp versus webtoon zero gap, .75 viewport tap scroll, long-press visible item at y, 1-based display versus 0-based loader, resume/mode-switch synchronization |
| `ui/reader/KeyEventHandler.kt:10–29` | KeyDown Up/PageUp previous, Down/PageDown next; volume gating/inversion; KeyUp/unhandled propagate; do not invent Left/Right/Space actions |
| `ui/theme/Theme.kt:41–98`; `ui/Theme.kt:29–65`; `core/ui/.../PredictiveBack.kt:45–124` | Android dynamic/wallpaper/baseline/AMOLED, expressive motion/typography, shared-axis transitions, Back progress/cancel rollback and RTL sign; Escape/pop alone is not equivalent |

Listed destinations are not blanket full coverage.

Comment editing, replies, voting and BBCode, detailed settings subroutes,
common gallery menus, navigation-zone rectangles, archive passwords and
corruption, and save and share effects need further inventories.
