<img src="assets/logo/logo-on-navy.svg" alt="Typhra" width="279">

# Typhra

A minimalist, modern and highly customisable typing-practice app: an empty page while you
type, and a clear picture of your run when you stop. Built in Rust with the
[Rune](https://github.com/anomalyco/rune) GPU-rendered UI framework. One codebase runs natively
on desktop (macOS, Windows, Linux) and in the browser (wasm).

Typhra was called runetype until November 2026; the repository keeps that name for now.

Everything is local: results and settings stay on your machine, and no account is needed.

**Try it:** <https://wysnard.github.io/runetype/> in a browser, ideally one with WebGPU, or download
a desktop build from [Releases](https://github.com/Wysnard/runetype/releases).

See [IDENTITY.md](IDENTITY.md) for what the app is and how it should look,
[PLAN.md](PLAN.md) for scope, architecture and milestones, and [CONCEPT.md](CONCEPT.md) for the
motion and effects of the optional themes.

## What it does

- **Modes:** time (15/30/60/120 s, or any length up to an hour), words (10/25/50/100, or any count
  up to 5000), quotes (short/medium/long), zen (free typing) and custom text. Optional
  punctuation, capitals and numbers, each on its own.
- **Typing engine:** per-character correct / incorrect / extra / missed states, backspace and
  word-backspace (Ctrl or Option + Backspace), stop-on-error, confidence and blind modes.
- **A clean typing screen:** while you type there is the passage, a countdown and a thin line
  along the top that grows with the time used (or the text done). The mode bar, the menu and
  the shortcut line come back when you stop. The caret is spring-animated and placed from
  measured glyph positions, so any font works, monospace or not. A small label over the
  passage warns you while Caps Lock is on.
- **Results:** a word chart first (one block per word: wide is slow, tall is fast, the accent
  colour marks a mistake), then words a minute, accuracy, consistency and mistakes in one ruled
  row. For fast words with fewer than five timed characters, the chart fills the remaining
  intervals with the median time between keys. This keeps quick taps from dwarfing the other
  bars. Word durations and the overall score stay unchanged. You can start the next test,
  repeat it, drill slow or mistyped words, replay the run at 1×, 2× or 4×, or export the
  replay as a video (on desktop, with `ffmpeg` installed).
- **Stats:** totals, personal bests per kind of test, speed and accuracy test by test, a
  sortable history table, and a key map of the keys you miss most or type slowest (which can
  bias practice words toward them).
- **Look:** eight themes (Navy is the default; Slate is the old charcoal and yellow, Paper is
  light; Rune, Neon, Glass, Chrome and Terminal add materials), themes importable from JSON,
  any installed font for the whole app, three caret shapes, two icon sets (cut and round).
  Themes can be tried before they are chosen: the app takes on the theme highlighted in the
  command palette, font included, or the colours of the swatch under the pointer in Settings.
  A theme is a preset of settings
  you can see and change on the settings screen: its colours, the background (flat, grain or
  gradient, never moving while you type), typed letters (plain or a soft glow that stops at
  the caret), mistakes (underline or ember), caret glow, keycaps (flat or plastic, through
  `rune-fx`) and how a personal best is celebrated. Changing any of them on a built-in theme
  makes your own copy and leaves the preset as it was. **Motion** (`off · snappy · smooth ·
  bouncy`, smooth by default) sets how things move. If frames start dropping, the theme's GPU
  effects pause by themselves for the session.
- **Pace ghost:** an optional second caret running at your personal best for the test.
- **Extras:** optional on-screen keyboard (QWERTY, AZERTY, Dvorak, Colemak), synthesised key
  sounds (off by default; click, typewriter, thock, stone, synth, or whichever suits the theme),
  a command palette for every setting, and your own word lists.

### Keys

| Key | Does |
| --- | --- |
| `Tab` then `Enter` | next test with new words (the first `Tab` focuses the restart button) |
| `Tab` / `Shift` + `Tab` | move on through the mode bar, the menu and the actions; `Enter` presses |
| `Esc` | next test too |
| `Ctrl`/`Option` + `Backspace` | delete the word |
| `Enter` (zen mode) | finish |
| `Cmd`/`Ctrl` + `Shift` + `P` | command palette |
| `Cmd`/`Ctrl` + `,` | settings |
| `/` or just type (settings) | search the settings; `Esc` clears the search |

## Run it

Rune pins its Rust toolchain; `rust-toolchain.toml` makes rustup install the right one.

```sh
cargo run -p typhra              # the desktop app
cargo run -p typhra --release    # optimised
```

On Linux, install the build dependencies first:
`sudo apt-get install libxkbcommon-dev libwayland-dev` (see Rune's README for other distros).

### In the browser

```sh
# once: the wasm-bindgen CLI must match the version in Cargo.lock (the script says which)
cargo install wasm-bindgen-cli --version <version> --locked

web/build.sh                       # builds dist/ (use --dev for a fast unoptimised build)
python3 -m http.server 8000 -d dist
```

The page draws with WebGPU and falls back to a slower CPU canvas where there is none. `scripts/web-smoke.py dist --type` loads the built page in
headless Chrome and checks that it starts and takes keys; CI runs it before every deploy.
`web/build.sh --opt` adds a `wasm-opt -Oz` pass for a download about a tenth smaller, but only
use it with a recent binaryen and run the smoke test afterwards: an old one produces a module
browsers refuse to start. Pushing to `main` builds and publishes the folder to GitHub Pages
(`.github/workflows/pages.yml`).

### Development

[AGENTS.md](AGENTS.md) is the short guide to the code: where things live, the Rune idioms the
app uses and the project's rules. It is written for coding agents and reads as well for people.

```sh
scripts/check.sh                   # what CI's lint and test jobs run: fmt, clippy, every test
scripts/check.sh --fix             # formats the code instead of checking it
scripts/check.sh --snapshots       # also renders every scene headless

# Rune's CLI: pin checks and the hot-reload loop
cargo install --git https://github.com/anomalyco/rune --rev <rev in Cargo.toml> rune-cli
rune check --pins-only
rune dev --manifest-path crates/app/Cargo.toml
```

Debug builds carry Rune's headless tooling, so the app can be rendered and driven without a
window:

```sh
cargo run -p typhra -- --list-scenes
cargo run -p typhra -- --scene results-best --snap results.png --at 2
cargo run -p typhra -- --scene scripted --script crates/app/scripts/session.json --video session.mp4
scripts/snapshots.sh               # every scene, plus a recorded session through to its results
```

Headless runs and tests use an in-memory store and a fixed seed: they never touch your data.

## Layout

```
crates/core      typhra-core: the engine, stats, word lists, settings and history models.
                 No UI dependency; unit- and property-tested.
crates/storage   typhra-storage: a storage trait with file (desktop) and localStorage (web)
                 backends.
crates/app       typhra: Rune views, theming, input wiring, effects; the desktop binary and
                 the wasm library.
assets/          word lists, quotes and themes.
web/             index.html and the build script for the browser.
```

## Your data

| | Where |
| --- | --- |
| macOS | `~/Library/Application Support/typhra/` |
| Linux | `$XDG_DATA_HOME/typhra/` (or `~/.local/share/typhra/`) |
| Windows | `%APPDATA%\typhra\` |
| Browser | `localStorage` for the page's origin |

`settings.json`, `history.json` and `themes.json` are plain JSON; `fonts/` holds the fonts
your themes name, downloaded once. Every result has a UUID v7
id, a UTC timestamp, a schema version and its raw keystroke log, so histories can be merged
across devices later without renumbering anything. (The browser keeps keystroke logs for the
latest 50 results only; the numbers are kept for all of them.) `TYPHRA_DATA_DIR` overrides the
location. A `runetype` folder (or `runetype.` entries in the browser) from before the rename
is carried over the first time Typhra starts.

### Your own word lists

On desktop, drop JSON files into a `words/` folder beside those files and they appear in
settings and the command palette:

```json
{ "name": "french_200", "language": "french", "words": ["le", "de", "un", "être", "et"] }
```

### Your own themes

Change anything about a built-in theme in Settings and you get your own copy. Double-click
its swatch to rename it (Enter saves, Escape cancels), or use "theme: rename…" in the command
palette. **copy as json** (or "theme: copy as json" in the command palette) puts the
current theme on the clipboard; Settings → theme → **import…** takes it back, on any device.
Three colours are a whole theme; the rest is optional:

```json
{
  "name": "Mint",
  "light": { "bg": "#f2fbf6", "text": "#10231a", "accent": "#0f9d68" },
  "effects": {
    "surface": "grain", "ignition": "glow", "error": "ember",
    "caret": "glow", "keycaps": "plastic", "celebration": "big"
  }
}
```

Use a `"dark"` section instead for a dark theme. Optional colours: `sub` (untyped text),
`error`, `error-extra`. Every `"effects"` entry is optional and defaults to the plain choice
(`flat`, `plain`, `underline`, `plain`, `flat`, `small`); the settings screen names them
background, typed letters, mistakes, caret glow, keycaps and personal best. Optional `"sound"`: `click`, `typewriter`, `thock`, `stone` or `synth`,
played when the sound setting is "theme". The bundled themes in `assets/themes/` are written the same way.

## Metrics

Five characters are one word, as on Monkeytype.

- **WPM**: correct characters in correct words, and the spaces after them, per minute ÷ 5.
- **Raw WPM**: everything typed, right or wrong.
- **Accuracy**: correct keystrokes ÷ all keystrokes. A mistake you fixed still counts.
- **Consistency**: how even your per-second raw speed was, 0–100.

## Licence

MIT, see [LICENSE](LICENSE). No font ships with the app: the fonts themes name,
[Archivo](https://github.com/Omnibus-Type/Archivo),
[Sometype Mono](https://github.com/googlefonts/sometype-mono),
[JetBrains Mono](https://www.jetbrains.com/lp/mono/), [IBM Plex Mono](https://github.com/IBM/plex),
[Space Mono](https://github.com/googlefonts/spacemono), [Courier Prime](https://github.com/quoteunquoteapps/CourierPrime),
[VT323](https://github.com/phoenixart/VT323) and [Crimson Text](https://github.com/googlefonts/Crimson), are under the SIL Open Font License 1.1
and are downloaded from [Fontsource](https://fontsource.org) when a theme or the font setting
first needs them. The desktop keeps them in the data folder's `fonts/` and deletes one once no
theme names it. The quotes in
`assets/quotes/` are from public-domain works. Rune is MIT, © Anomaly.
