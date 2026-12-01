# Working on Typhra

Typhra is a minimalist typing-practice app in Rust, drawn with the Rune GPU UI framework. One
codebase is the desktop app and the browser app. The repository and its folder are still
called `runetype`, the app's name before November 2026; everything the user sees says Typhra.

What the app is for and how it should feel: [IDENTITY.md](IDENTITY.md) (wins where documents
disagree), [CONCEPT.md](CONCEPT.md) (motion and effects) and [PLAN.md](PLAN.md) (scope and
phases). Read the relevant section before changing how something looks or behaves.

## Check your work

```sh
scripts/check.sh               # what CI's lint and test jobs run: fmt check, clippy, all tests
scripts/check.sh --fix         # the same, but formats the code instead of checking it
scripts/check.sh --snapshots   # also renders every scene to target/snapshots
```

`.cargo/config.toml` sets `RUNE_SYSTEM_FONTS=off` for everything cargo starts, as CI does, so
text is measured with the bundled faces only and headless tests agree across machines. To try
your installed fonts in a dev run, override it: `RUNE_SYSTEM_FONTS=on cargo run -p typhra`.

The one CI check `check.sh` leaves out is `rune check --pins-only`, which needs Rune's CLI
(see README.md, Development).

## Crates

| Crate | Package | What lives there |
| --- | --- | --- |
| `crates/core` | `typhra-core` | The engine (`engine.rs`), stats, word lists and quotes, the settings model (`config.rs`), history, the per-key heatmap, a seedable RNG. No UI dependency. |
| `crates/storage` | `typhra-storage` | The `Storage` trait with file (desktop) and `localStorage` (web) backends, plus an in-memory one. Carries over legacy `runetype` data. |
| `crates/app` | `typhra` | The UI: views, theming, input, effects. The desktop binary (`main.rs`) and the wasm library. |

Logic that does not need to draw belongs in `typhra-core`, where it can be unit- and
property-tested.

## Where things are in `crates/app/src`

- `lib.rs`: `spec()` builds the `AppSpec` (window, `init`, `view::view`, `on_key`, `poll`,
  fonts) and `SCENES`, the named starting states for headless runs. `app()` adds the effects
  compositor; `start()` runs it.
- `state.rs`: `State` and every method that changes it. Views read `State`; handlers call
  these methods. Nothing here draws. `theme_library.rs` holds the themes and their stored
  documents (import, tweak, rename, remove) and is tested without the UI; `State` wraps it
  with the notices and settings changes. `history_table.rs` orders the stats table's rows.
- `view.rs`: the root view (page, header, footer, the current screen, overlays). Screens are in
  `view/`: `typing.rs`, `results.rs`, `stats.rs`, `settings.rs`, `dialogs.rs`, `keyboard.rs`,
  `chart.rs`.
- `ui.rs`: the shared look (`Look`, margins, type styles) and small controls.
- `palette.rs`: the command palette and its `Action`s. Every setting is reachable from here.
- `settings_registry.rs`: every plain on/off or pick-one setting, described once (key, title,
  help, search words, palette label, how to read and write it). The palette and the settings
  screen build those rows from it; its doc comment says how to add a setting, and its tests
  fail if an entry is missing from either place.
- `keys.rs`: every element key, as a constant or a small function (`keys::setting("theme")`).
  Use these rather than spelling a key out; `scripts/snapshots.sh` and
  `crates/app/scripts/session.json` still name a few keys as plain strings.
- `input.rs`: the window's `on_key` (typed text goes straight to the engine) and the per-frame
  `poll`.
- `theme.rs`: themes as data (`Theme`, `Tweak`). `fx.rs`: heat, the hidden flow meter.
  `gfx.rs`: the `rune-fx` effects compositor. `fonts.rs`: font choices and on-demand downloads.
  `sound.rs`: synthesised key sounds. `icons.rs`: the icon drawings.
- `route.rs`: links to and from the address bar. `replay.rs`: replaying a test's keystroke log.
  `export.rs`: replay to video (runs the app headless). `demo.rs`: scripted typing for scenes
  and tests. `platform.rs`: wall clock and seeds.

## Rune, the way this app uses it

Rune is pre-release and pinned to one git rev in the root `Cargo.toml`: `rune`, `rune-kit`,
`rune-fx` and every `[patch.crates-io]` entry share it, and `rune check --pins-only` checks
that. Never change one pin on its own. When you need to know what a Rune API does, read its
source at that rev rather than guessing:
`~/.cargo/git/checkouts/rune-*/<first 7 characters of the rev>/crates/` (`rune/src/el.rs`,
`rune/src/el/tx.rs`, `rune/src/runtime/cx.rs`, `rune-core/src/live.rs`, `rune-edit`), or ask
`cargo metadata --format-version 1` for the `rune` package's `manifest_path`. The checkout has
its own `AGENTS.md` and `ARCHITECTURE.md`.

- **Views** are functions `fn(&State, &mut Cx<State>) -> El` that rebuild the tree from state.
  Elements are builder chains: `row()`, `col()`, `text(..)`, `el()`, `spacer()`, then
  `.key(keys::NAME)`, `.role("link")`, `.label(..)`, `.font(..)`, `.color(..)`, `.gap(..)`,
  `.child(..)` / `.children(..)`. Keys are stable ids: tests, focus, scrolling and layout reads
  find elements by them, so keep a key when you restyle an element.
- **Handlers** change state: `.on_press(|s: &mut State| ..)`, or `.on_press_tx(|s, tx| ..)`
  when they also need a `Tx`. `AppSpec::on_key` and `poll` get one too.
- **`Tx`** asks the runtime for things besides the state change: `tx.focus_when_shown(key, ring)`
  for an element that appears with this change, `tx.scroll_into_view(key)`, `tx.blur()`, and
  `tx.instant()` / `tx.animated()` to land a change at once or on its springs (input commits
  animate by default).
- **`Cx`** reads the last layout while building: `cx.layout_size(keys::STAGE)` gives a keyed
  element's size, `None` on the first frame, so always have a fallback.
- **`LiveText`** (in `State`, bound with `.live_text(&s.timer_text)`) redraws a label without
  rebuilding the view; the timer and live WPM use it from `poll`.
- **`TextEdit`** holds a text field's contents and selection (`State::palette_query` and the
  like), shown with `text_input`.
- **Headless**: debug builds take `--list-scenes`, `--scene NAME`, `--snap FILE.png`, `--tree
  FILE.json`, `--at SECONDS` (or `--at mark:NAME+SECONDS`), `--script FILE` and `--video`.
  Tests build `typhra::app().init(..).headless_runtime(size, Env::new(true, 1.0))` and drive
  the `Runtime` with `rt.key(..)`, `rt.frame(dt)` and `rt.elements()`.

## Seeing and testing a change

```sh
cargo run -p typhra -- --list-scenes
cargo run -p typhra -- --scene results-best --snap out.png --at 2
cargo run -p typhra -- --scene settings --tree out.json --at 2    # the element tree as JSON
scripts/snapshots.sh                                              # every scene into target/snapshots
```

Open the PNGs to look at a visual change. A new screen or state worth seeing gets a scene in
`SCENES`.

- `crates/app/tests/ui/`: the real app in a headless `Runtime`, driven by keys and presses on
  a virtual clock. One test binary: `main.rs` has the helpers, and each module holds one
  topic (`typing`, `results`, `stats`, `settings`, `palette`, `themes`, `navigation`). Add a
  test for anything a user does; run one module with `cargo test -p typhra --test ui themes::`.
- `crates/app/tests/link.rs`: links and history, on `State` alone.
- `crates/core/tests/properties.rs`: proptest properties of the engine and stats. Unit tests
  sit beside the code in `#[cfg(test)]` modules.

## Rules

- **Never silently change or drop a user's choice.** A built-in theme is never edited: the
  first change makes the user's own copy and switches to it (`State::tweak_theme`). When a
  setting moves or goes away, keep what the user chose, as a new theme if need be, and tell
  them with a notice (`State::keep_round_icons` is the model). Stored documents keep fields
  this version doesn't read.
- **Headless runs and tests never touch user data**: they use `State::ephemeral(seed)`, an
  in-memory store with sound muted and a fixed seed.
- **The name is Typhra** in code, UI and docs. Only the repository, its folder and the legacy
  data migration (`runetype` folders and `runetype.` keys) use the old name.
- `#![forbid(unsafe_code)]` in every crate.
- **Comments and docs** are plain, full sentences in British English that say why, not what.
  Module docs (`//!`) open each file with what it is for. Match the voice of the file you are
  in, and keep README.md accurate when behaviour it describes changes.
- Format with the repository's `rustfmt.toml` (140 columns: builder chains stay on one line
  where they fit). Clippy runs with `-D warnings`.
