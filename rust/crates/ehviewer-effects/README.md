# ehviewer-effects

The platform effects the screens request, independent of the UI toolkit: a
typed port, the events that come back, and the rules the platform
implementations share. Depends on `ehviewer-domain` (the system bars effect)
and `tokio` (the event channel).

## Modules

- `request`: `Request`, one variant per effect: copy text or an image, share
  a text or an image, open a URL (a custom tab on Android), open an address with the application
  that handles its scheme and type (a magnet link, a zip), queue a download of an
  address with the platform's download manager (stored below the shared
  downloads directory, notified when complete), open a settings
  screen (open by default, application details, the internet panel), pick a
  directory tree, create a document, open a document or pick an image, ask a
  permission, authenticate with a biometric or the device credential, keep the
  screen on, hold or release the orientation, set the brightness, change the
  system bars, mark the window secure, send the application's task to the
  background, set the application language and hand a package file to the
  system installer.
  `Uri` is an address the platform hands out; `Permission` is the storage
  write or the notification permission.
- `port`: the `Effects` trait. `perform` returns an `Outcome` (`Done`, or
  `Started` with a `Ticket` when the user answers later) or an `Error`
  (`Unsupported`, `NoHandler`, `Denied` for a permission the user still has to
  give, `Failed`). The queries are
  `authentication_supported`, `clipboard_url`, `metered_network`,
  `app_language`, `bars_visible`, `display_name` (what a document's provider
  calls it), `permission_granted`, `may_install_packages`
  and `app_links_unverified`. The media store
  calls are `pictures_directory`, `insert_image`, `open_for_read`, `open_for_write`,
  `delete_document`, `publish_image` and `delete_image`. `Unsupported` is a host without any
  effect.
- `event`: `channel` makes a `Sink` for the platform and the `Events` the
  application reads. An `Event` is a picker's address or dismissal, a
  permission answer, an authentication result, or `Unavailable` for a request
  no screen or app could take; each carries its `Ticket`.
- `sdk`: what the API level decides: scoped storage, who announces a copy,
  the sensitive clip mark, clipboard classification, the internet panel, the
  open-by-default screen and the notification and storage permissions.
- `share`: `SendIntent`, the content of a text or image share and which
  chooser title it takes. `mime`: the image type of a name by its extension.
- `settings`: `Screen` with its intent action, its package data and its API
  level.
- `window`: `Brightness` (the setting from -75 to 100 and the window value).
  The orientation a request holds is
  `ehviewer_domain::reader_options::Orientation`.
- `language`: `AppLanguage`, the system's or a tag, with the setting value
  and the tag of a locale.
- `clipboard`: which clipboard text a link prompt may read.
- `gallery`: `NewImage`, the media store record of a saved image (pending
  below `Pictures/EhViewer` with scoped storage, otherwise at its path in the
  shared pictures directory), the picture paths and the directory preparation.
- `desktop`: `Desktop`, the port on a desktop host: `wl-copy`, `xclip` or
  `pbcopy` copy text, `xdg-open`, `open` or `rundll32` open an `http` or
  `https` address, and `delete_document` removes the file a path or `file://`
  address names; every other effect is `Unsupported`. `Runner` runs the
  programs; `Process` is the host's.
- `recorder`: `Recorder`, an `Effects` that records requests and answers
  from values a test sets; its document file is the one that
  `open_for_read`, `open_for_write` and `delete_document` act on.

## Checks

Every module has host tests; the Android implementation is in
`ehviewer-android`.
