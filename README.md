# EhViewer

**English** · [简体中文](docs/i18n/zh-CN/README.md) · [繁體中文](docs/i18n/zh-TW/README.md) · [日本語](docs/i18n/ja/README.md) · [한국어](docs/i18n/ko/README.md)

An unofficial E-Hentai and ExHentai application for Android: a Rust core under
a Compose Multiplatform UI. Its look, interactions and usage follow the original
EhViewer Android application closely.

| List | Grid | Gallery | Drawer |
| --- | --- | --- | --- |
| <img src="client/android/src/test/screenshots/gallery_list/list_detail.png" alt="Gallery list" width="190"> | <img src="client/android/src/test/screenshots/gallery_list/list_grid.png" alt="Gallery grid" width="190"> | <img src="client/android/src/test/screenshots/gallery_detail/compact_detail.png" alt="Gallery page" width="190"> | <img src="client/android/src/test/screenshots/drawer/dark.png" alt="Drawer in Chinese and the dark theme" width="190"> |

The pictures are the screenshots the UI tests compare every build with, so the
covers are test patterns.

## Features

- **Browse** the front page, subscriptions, popular galleries, toplists,
  favorites and history. Search with filters, by image or with saved quick
  searches, and block uploaders, titles, tags and comments.
- **Look closer**: tags with votes and translations, ratings, comments,
  previews, torrents, archives and newer versions of a gallery.
- **Read** page by page or in a continuous column, with tap zones, volume keys,
  color filters and border cropping. The reader opens galleries of the site,
  downloads, and archives on the device: ZIP/CBZ, RAR/CBR, 7z/CB7 and TAR/CBT,
  with a password too.
- **See every page well**: JPEG, PNG, WebP, GIF, BMP and ICO, animated GIF and
  WebP included, and HEIC and AVIF where Android decodes them. ICC colors are
  respected, and a large page is scaled down as it is decoded, so it needs
  little memory.
- **Download** to a folder of your choice, sorted by labels, as page files or as
  CBZ archives with metadata. When an uploader replaces a gallery, only the
  pages that changed are downloaded.
- **Keep it private**: an application lock, no screenshots on request, and
  connections that trust the certificate roots of the system only.
- **Feel at home**: Material 3 with dynamic colors, a black dark theme, and the
  interface in English, German, Spanish, French, Japanese, Korean, Norwegian,
  Thai, Turkish and simplified and traditional Chinese.

## Get the application

It runs on Android 8.0 (API 26) and later on `arm64-v8a`, `x86_64` and
`armeabi-v7a`. The [CI workflow](.github/workflows/ci.yml) builds a debug APK
for the three on every push and attaches it to its run as
`ehviewer-rust-<commit>`. To build one yourself, see
[Building](docs/building.md).

Its application ID is `moe.tarsin.ehviewer.rust`, so it installs beside the
original application and does not replace it.

## Build it

With JDK 25, Rust through `rustup` and the Android SDK and NDK in place:

```sh
./gradlew :android:assembleDebug   # build/android/ehviewer-rust.apk, arm64-v8a
```

[Building](docs/building.md) has the exact versions, the other ABIs and the
release build.

## Repository

| Path | Contents |
| --- | --- |
| `rust/` | The application library (`apps/ehviewer`, `libehviewer.so`), its crates, patched upstream crates and test data |
| `client/` | The Compose UI and generated bindings (`shared/`) and the Android application (`android/`) |
| `gradle/build-logic/` | Included Gradle build: the Cargo, bindings, formatting, coverage and APK verification plugins |
| `tools/` | Parity lanes (`parity/`) and workspace gates (`xtask/`, `cargo xtask`) |
| `docs/` | The documents below and their translations (`i18n/`) |

## Documentation

- [Building](docs/building.md): requirements, debug and release APKs, signing and
  publishing.
- [Architecture](docs/architecture.md): the UI and the core, packages and
  dependency direction.
- [Testing](docs/testing.md): the checks of a commit, test layers and coverage.
- [Style](docs/style.md): formatting, naming, comments and translations.
- [UI contract](docs/ui-parity.md): every screen against the original.
- [Roadmap](docs/roadmap.md): the next steps and the open device checks.

## Contributing

Bug reports use the [issue form](.github/ISSUE_TEMPLATE/bug-report.yml). A change
passes the [checks](docs/testing.md#checks) and follows the
[style](docs/style.md). Never put cookies or other credentials into a report or
a log.

## License

GPL-3.0-or-later; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
