# ehviewer-updater

The application updater: finds a newer release or CI build of the installed
application, downloads its package and prepares its install. Nothing here
contacts a fixed address; the server is an `Endpoint` and the installed build
is an `Installed`, both supplied by the host. Depends on `ehviewer-domain`
(the update policy), `ehviewer-net` (the response decoding),
`ehviewer-http` and `ehviewer-engine` (the transport), `ehviewer-archive`
(the update ZIP and the APK manifest) and `ehviewer-preferences`.

## Modules

- `Updater`: `check`, `download` and `install` over one `Engine`, `Endpoint`,
  `Installed` and preferences file. Nothing runs by itself; a screen calls it
  (the application's startup check is `check(false)` once the network is up).
- `Endpoint`: the repository's API URL (`Endpoint::github("owner/name")`
  or `Endpoint::at(url)`) and an optional bearer token that only requests to
  the API's host carry.
- `Installed`: the application id, version name, abbreviated commit and its
  time, whether the build is a snapshot, the flavor and the ABIs.
- `settings`: `Settings` reads and writes `ci_update_channel` (default: the
  build is a snapshot), `update_interval_days` (7), `last_update_time`
  (the build's commit time) and reads `timeout_speed_level` (6).
- `download`: `fetch` streams a package into a scratch file beside the target,
  extracts an update ZIP (a URL ending in `zip`) into a second one, requires
  the APK to declare the installed application id, and renames it onto the
  target. `Progress` follows every chunk; dropping the future cancels the
  transfer and removes the scratch files.
- `install`: `Flow` is the install as data (see below).

## Behaviour

- A check is due when forced, or when the interval is not zero and the last
  check is older than the interval (days, saturating, signed); its time is
  stored before the server is asked. The release channel reads
  `<api>/releases/latest`, picks the first asset whose name contains the
  flavor and the first ABI (universal for an ABI without a binary; else the
  first asset) and offers the release when its tag differs from the version
  name. The CI channel reads the repository, the latest successful push run of
  `ci.yml` on its default branch and the run's artifacts, picks the artifact
  the same way in name order, and offers the run when the first seven
  characters of its commit differ from the installed commit; the changelog is
  the first line of every commit message since the installed commit and its
  author, or the run's title when the comparison fails.
- JSON responses are at most 2 MiB and read within the client's request
  timeout; a failing status is an error. A package is at most 512 MiB; an
  empty body, a response head later than 10 s and a transfer below the speed
  of `timeout_speed_level` (2^level KiB/s, none at level 3) are errors. A
  non-ZIP download is requested as `application/octet-stream`.
- The install is a `Flow` of steps the platform runs and answers: from API 26
  the platform is asked whether the application may request package installs
  (`Step::CanInstall`); if not, the permission is requested
  (`RequestPermission`) and, when refused, the "install unknown apps" screen of
  the application opens (`OpenSettings`) before the permission is requested
  again; a last "no" is `Denied`. `Install(View)` carries the file provider
  authority (`<application id>.fileprovider`), the file, the action
  `android.intent.action.VIEW`, the type
  `application/vnd.android.package-archive` and the flags new task and read
  URI grant. `Flow::start` and the download both refuse an APK whose
  application id is not the installed one.
- Errors carry no URL, path, body or token.

## Checks

Tests run against loopback servers on `127.0.0.1`, temporary directories and
preferences files; none reaches another host. The coverage gate requires 95%
line and function coverage per source file.
