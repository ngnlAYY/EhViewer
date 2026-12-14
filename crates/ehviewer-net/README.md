# ehviewer-net

What the site looks like from the client: URL shapes, request building, HTML
and JSON parsing, cookies and the HTTP decisions around an exchange. Parsers
take bytes or text, so everything runs on the host against offline fixtures.
Depends on `ehviewer-domain` for its output contracts.

## Modules

- `gallery`, `home`, `news`, `torrent`, `user_config`, `tag_translation`,
  `reader`, `updater`: page and API parsers and their request shapes.
- `auth`: sign-in requests and their answers, without credentials leaving
  the caller.
- `cookie`: the cookie jar rules, replayed against a Ktor oracle corpus
  (`parity/ktor-cookies`).
- `exchange`, `engine_decision`, `http_defaults`, `cache_keys`: what to
  send, which engine runs it, and how answers are cached.
- Private: `html`, `text` (parsing helpers), `test_support`.

## Evidence and gates

Fixtures are real pages recorded offline in `test_data/`; tests never reach
the network. Each owner has an independent 95% line and function gate in
`scripts/check_*_coverage.py`.
