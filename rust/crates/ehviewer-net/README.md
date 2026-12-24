# ehviewer-net

What the site looks like from the client: URL shapes, request plans, HTML and
JSON parsing, cookies and the HTTP decisions around an exchange. Parsers take
bytes or text, so everything runs on the host against offline fixtures.
Depends on `ehviewer-domain` for the page types it produces.

## Modules

- `gallery`, `home`, `news`, `torrent`, `user_config`, `tag_translation`,
  `reader`, `updater`: page and API parsers and their request shapes. Parsers
  return the domain page type or an [`Error`].
- A metadata record names the newest version of a replaced gallery
  (`current_gid`, `current_key`). `gallery::metadata::parse` carries it on each
  item; `gallery::metadata::parse_versions` reads only that, and tells the items
  the site refuses apart from the others.
- `tag_translation` bounds its input (`MAX_INPUT_BYTES`);
  `gallery::image_hash` hashes an image file for a search by image;
  `gallery::site_links::SiteLinks` implements the shell's `Links` over the
  list, detail and page URL grammars.
- `auth`: sign-in and profile response parsing; credentials never enter it.
- `cookie`: Ktor's cookie codec and the cookie-store steps (`SiteCookies::mpv_available`: the Hath perks include `q`), replayed against
  the oracle corpus `test_data/ktor_cookies.tsv` (`tools/parity/ktor-cookies`).
- `exchange`, `engine_decision`, `http_defaults`, `cache_keys`: the request
  plan of each exchange (a `Plan` may carry its own `Accept`), the decisions made on its response, the default
  headers and timeouts, and the image and thumbnail cache keys.
- `hex`: the lowercase hexadecimal encoder the workspace uses.
- Private: `html`, `text` (parsing helpers).

## Checks

Fixtures are pages recorded offline in `test_data/`; tests never reach the
network.
