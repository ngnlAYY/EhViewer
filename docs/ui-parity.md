# UI contract: the original EhViewer application

The UI of the Rust application matches the original EhViewer Android
application pixel for pixel: presentation, interactions and feedback. A
functionally similar redesign, the default egui theme or simplified gestures
is not acceptable. Stock egui controls are not Material 3 equivalents.

## Acceptance

For every screen, record the original source anchors, compact and expanded
layout, resource qualifiers, locales and RTL, theme, wallpaper and AMOLED
modes, density and font scaling, insets and keyboard state. Reuse the original
assets, wording and component and navigation order. Original quirks are not
fixed and no other reader shortcuts are added.

Source contracts and pure-state tests are necessary but not sufficient. The
reference is the original's Roborazzi screenshot baselines, read from commit
`11c2e80c3` through `parity/tools/original.py`. Acceptance compares original
and Rust screenshots and interaction traces on the same device and settings,
over idle, pressed, focused, disabled, error, loading, empty, selected and modal
states, ripple, shapes and motion, scroll position, animations and Back
cancellation. It includes CJK composition, paste, selection, autofill, hardware
input and TalkBack. No tolerance or feature waiver is approved.

## Sign-in

- `crates/ehviewer-signin/src/state` holds the sign-in reducer; its tests are
  `crates/ehviewer-signin/tests/state.rs`. Rules: an active job blocks
  submit; username then password are checked for exact emptiness, without
  trimming; errors stay until the next submit reaches the field and the error
  icon replaces the visibility toggle; the password reveals the last typed
  character; submit shows focus, then the spinner, then the request; a failure
  hides the spinner and awaits confirmation while busy; an accepted or
  cancelled request keeps the spinner and an obsolete completion hides it;
  guest termination changes neither errors nor spinner; registration and
  WebView are not disabled by the busy state; local callback IDs never replace
  session tokens or store credentials.
- `crates/ehviewer-signin/src/layout` computes widths and places the compact,
  medium and expanded containers from caller-measured allocations, with the
  original modifier order, error padding, button order, shared row scroll,
  effective system-bar insets and an independent outer spinner.
- `crates/ehviewer-ui/src/signin/artwork` renders the 108dp logo from generated
  source coordinates, colors and transforms; `scripts/export_signin_artwork.py
  --check` rejects drift.
- `parity/fixtures/signin` binds the original presentation to source hashes:
  inputs, 12 locales, dimensions and qualifiers, logo and license, theme
  branches. The expanded width threshold is the window-core lower bound of
  840dp; runtime resource resolution is not reproduced.

- `crates/ehviewer-screens/src/sign_in` and `src/web_view_sign_in` are the
  models of the two screens. Their tests port the cases of the original's
  `SignInControllerTest`, `WebViewSignInControllerTest` and
  `SessionControllerTest`, and `crates/ehviewer-data/tests/services/session.rs`
  those of `SignInFlowParityTest`: the sign-in job states, the failure dialog,
  guest mode, the links, the page decisions and completion outcomes, the
  generation rules of the session and the four follow-up requests with the
  `ExHentai` probe.
- `crates/ehviewer-screens/src/gallery_list` is the model of the gallery list
  destinations. Its tests port the paging cases of `ListPagingTest` and
  `ListPullTest` (page size 25, prefetch 20, numbered and linked loads, the pull
  at the start and elsewhere) at commit `11c2e80c3`.
- `crates/ehviewer-screens/src/reader` is the model of the reader. Its tests
  follow `ReaderScreen.kt`, `ReaderScreenState.kt`, `SliderPagerDoubleSync.kt`,
  `KeyEventHandler.kt`, `PageActionsState.kt`, `Utils.kt` and the settings
  pages at commit `11c2e80c3`: the first pages and the navigation overlay, the
  archive password dialog, the slider and pager sync, the volume keys, the
  window effects of the orientation and the brightness, the color overlay
  modes and every page action with its messages. A gallery archive that a
  download holds is not opened (the download directory gives no file handle),
  and a password an archive accepted is not saved.

Source anchor: `app/src/main/kotlin/com/hippo/ehviewer/ui/login/SignInScreen.kt:77-379`.

## Android input gates

The pinned native backend has gaps that the application must close on a device:

- winit's Android password purpose and cursor-area calls do nothing. The
  patched winit raises raw text and action events to one owner; they reach only
  the diagnostic page. UTF-16 spans are kept apart from UTF-8 text. Native
  events carry no focus IDs, and GameTextInput coalesces text and overwrites
  pending actions, so text and action pairs are neither chronological nor
  atomic.
- The stock password mask differs from the original's 1500 ms reveal of the
  last typed character, its blur, selection, paste and secure clipboard
  behaviour. Never log real input.
- AccessKit's password flag provides no username/password autofill structure;
  stable virtual IDs, values, focus and lifecycle must be owned in Rust.
- Bundled egui fonts are not Android's system fallback; mixed-direction caret
  behaviour is open.
- Content-rect and inset notifications are ignored; the surface size must be
  reconciled with the effective bars and IME exactly once.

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
| `ui/MainActivity.kt:183–270,283–402,409–528` | Drawer item/order, signed-out/configured/offline startup, restored stack, intent/notification/clipboard dedupe, window−56dp drawer width, blur 0→10, swipe and side-sheet collision, inset/back precedence. Modelled by `ehviewer_domain::screen::shell` (`State`, `drawer`, `back`, `clipboard`, `intent`, `startup`, `snackbar`); `core/ui/.../{WindowSizeClass,SnackBarPadding,SystemUiController}.kt` by `shell::window`, `State::view` and `shell::system_bars` |
| `ui/screen/MainNav.kt:17–43` | List URL → detail URL → reader-page route precedence; typed args and page index. Modelled by `shell::destination` (`url_destination`, the `Links` trait the site parsers implement) |
| `ui/screen/SearchBarScreen.kt:164–345` | Suggestions/history/tag insertion, submit normalization, delete confirmation, clear versus image search, expanded Back/drawer distinction, IME Search and non-touch focus escape |
| `ui/screen/GalleryListScreen.kt:214–391,480–624` | Tap detail, long-press gallery actions, list/grid, quick-search sheet/swipe cancel, category/language/advanced filters, refresh/range, date versus Toplist 1..200, Whatshot control exclusions |
| `ui/screen/GalleryDetailContent.kt:195–407,460–810,915–928`; `GalleryDetailScreen.kt:190–330` | Read resume 1-based label, partial/offline state, download/remove confirmation, disabled chips, adaptive previews, tags/copy/votes, ratings min .5, comments/favorites/new version, archive/torrent/browser/SAF/share failure feedback |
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
| `ui/theme/Theme.kt:41–98`; `ui/Theme.kt:29–65`; `core/ui/.../PredictiveBack.kt:45–124` | Android dynamic/wallpaper/baseline/AMOLED, expressive motion/typography, shared-axis transitions, Back progress/cancel rollback and RTL sign (progress values in `ehviewer_domain::screen::shell::back`); Escape/pop alone is not equivalent |

Listed destinations are not blanket full coverage.

Comment editing, replies, voting and BBCode, detailed settings subroutes,
common gallery menus, navigation-zone rectangles, archive passwords and
corruption, and save and share effects need further inventories.
