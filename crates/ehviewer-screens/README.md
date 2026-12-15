# ehviewer-screens

The screen models: the stateful layer between the screen decisions of
`ehviewer-domain` and a renderer. It depends on no UI toolkit and no platform;
view data is semantic (rows, states, typed dialogs, text keys), never colors or
sizes. Depends on `ehviewer-domain` (the shell), `ehviewer-net` (the site's URL
grammars), `ehviewer-effects` (the platform port and its events) and `tokio`.

The list query of every gallery-list destination is
`ehviewer_net::gallery::list_url_parser::GalleryListUrlState`, because it is the
one value the site's URL parser produces and the list builders consume, so a
link, a keyword search and a saved list all name a list the same way.

## Modules

- `env`: `Env`, what the models need from the host: the runtime handle their
  work runs on and the platform `Effects`. `apps/ehviewer` implements it for
  its `Services`.
- `scope`: `Scope<M>` runs a screen's futures on the host's runtime and
  returns their results as messages; dropping or cancelling it aborts the work
  in flight. A `Slot` names one logical request: `begin` supersedes the earlier
  ones, and a result whose `Token` is no longer the slot's latest never reaches
  the model.
- `router`: `Router` owns the platform's `Events`. A request that waits for the
  user is registered under its ticket with the entry and tag that asked;
  `drain` returns the answers for entries still on the stack and drops the
  others.
- `view`: `Changes` is the revision counter models and the navigator bump when
  view data changes; a renderer reads `revision` or waits on `subscribe`.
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
  - `Factory` builds the `Model` of a destination; `Blanks` builds a `Blank`
    for every one.

## Tests

The tests run on a paused tokio clock with a recording platform and scripted
models: no network, no real time. They cover the start rules, restoring usable and
unusable saved stacks, stack changes, the shell's effects, URL opening, platform answers by
ticket, cancellation on leaving and stale results.
