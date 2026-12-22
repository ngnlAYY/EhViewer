# ehviewer-testing

What the tests of the workspace share:

- `Server`, a loopback HTTP/1.1 server. It records each request as a
  `Recorded` and answers with the `Reply` its handler gives, which can wait
  for a gate, stall in the middle of a body, arrive in chunks or break the
  protocol. `closed_origin` is an address nobody listens on.
- `site::Site`, a handler that plays the gallery site: preview pages, the
  multi-page viewer, reader pages, the API and the images. A test replaces the
  replies it cares about.
- `until`, the wait for an event on a channel.
- `scratch`, a new directory that is removed when the test's thread ends.

Only `[dev-dependencies]` name this crate. It depends on `tempfile` and
`tokio`.
