# runetype

A minimalist, fast typing-practice app inspired by [Monkeytype](https://monkeytype.com/),
built in Rust with the [Rune](https://github.com/anomalyco/rune) GPU-rendered UI framework.
One codebase runs natively on desktop (macOS, Windows, Linux) and in the browser (wasm).

Everything is local: results and settings stay on your machine, and no account is needed.

**Try it:** <https://wysnard.github.io/runetype/> in a browser with WebGPU or WebGL2, or download
a desktop build from [Releases](https://github.com/Wysnard/runetype/releases).

See [PLAN.md](PLAN.md) for scope, architecture and milestones, and [CONCEPT.md](CONCEPT.md) for
the visual and motion concept.

## What it does

- **Modes:** time (15/30/60/120 s), words (10/25/50/100), quotes (short/medium/long), zen (free
  typing) and custom text. Optional punctuation and numbers.
- **Typing engine:** per-character correct / incorrect / extra / missed states, backspace and
  word-backspace (Ctrl or Option + Backspace), stop-on-error, confidence and blind modes.
- **Live feel:** a spring-animated caret placed from measured glyph positions (so any font
  works, monospace or not), three lines of text that scroll on a spring, live timer and WPM, and
  chrome that hides while you type.
- **Results:** WPM, raw WPM, accuracy, consistency, character counts, a WPM-over-time chart with
  error markers, personal-best detection, a replay of the run at 1×, 2× or 4×, and (on desktop,
  with `ffmpeg` installed) export of that replay as a video.
- **Stats:** totals, personal bests per kind of test, trends, a sortable history table, and a
  keyboard heatmap of the keys you miss most or type slowest (which can bias practice words
  toward them).
- **Look:** seven themes (Slate is the default, Paper is light; Rune, Neon, Glass, Chrome and
  Terminal add materials), themes importable from JSON, any installed font, three caret shapes,
  and an **Effects** level: `off · subtle · full · unhinged` (subtle by default; full and above
  add GPU glow, error zaps, grain and plastic keycaps through `rune-fx`; unhinged on a glowing
  theme turns the caret into a real lamp with `rune-light`). If frames start dropping, the
  level steps down to subtle by itself for the session.
- **Pace ghost:** an optional second caret running at your personal best for the test.
- **Extras:** optional on-screen keyboard (QWERTY, AZERTY, Dvorak, Colemak), synthesised key
  sounds (off by default; click, typewriter, thock, stone, synth, or whichever suits the theme),
  a command palette for every setting, and your own word lists.

### Keys

| Key | Does |
| --- | --- |
| `Tab` | restart the same test |
| `Tab` then `Enter`, or `Esc` | new test |
| `Ctrl`/`Option` + `Backspace` | delete the word |
| `Enter` (zen mode) | finish |
| `Cmd`/`Ctrl` + `Shift` + `P` | command palette |
| `Cmd`/`Ctrl` + `,` | settings |

## Run it

Rune pins its Rust toolchain; `rust-toolchain.toml` makes rustup install the right one.

```sh
cargo run -p runetype              # the desktop app
cargo run -p runetype --release    # optimised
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

The page needs WebGPU or WebGL2. `scripts/web-smoke.py dist --type` loads the built page in
headless Chrome and checks that it starts and takes keys; CI runs it before every deploy.
`web/build.sh --opt` adds a `wasm-opt -Oz` pass for a download about a tenth smaller, but only
use it with a recent binaryen and run the smoke test afterwards: an old one produces a module
browsers refuse to start. Pushing to `main` builds and publishes the folder to GitHub Pages
(`.github/workflows/pages.yml`).

### Development

```sh
cargo test --workspace             # engine unit + property tests, storage, headless UI tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all

# Rune's CLI: pin checks and the hot-reload loop
cargo install --git https://github.com/anomalyco/rune --rev <rev in Cargo.toml> rune-cli
rune check --pins-only
rune dev --manifest-path crates/app/Cargo.toml
```

Debug builds carry Rune's headless tooling, so the app can be rendered and driven without a
window:

```sh
cargo run -p runetype -- --list-scenes
cargo run -p runetype -- --scene results-best --snap results.png --at 2
cargo run -p runetype -- --scene scripted --script crates/app/scripts/session.json --video session.mp4
scripts/snapshots.sh               # every scene, plus a recorded session through to its results
```

Headless runs and tests use an in-memory store and a fixed seed: they never touch your data.

## Layout

```
crates/core      runetype-core: the engine, stats, word lists, settings and history models.
                 No UI dependency; unit- and property-tested.
crates/storage   runetype-storage: a storage trait with file (desktop) and localStorage (web)
                 backends.
crates/app       runetype: Rune views, theming, input wiring, effects; the desktop binary and
                 the wasm library.
assets/          word lists, quotes, themes and the bundled font.
web/             index.html and the build script for the browser.
```

## Your data

| | Where |
| --- | --- |
| macOS | `~/Library/Application Support/runetype/` |
| Linux | `$XDG_DATA_HOME/runetype/` (or `~/.local/share/runetype/`) |
| Windows | `%APPDATA%\runetype\` |
| Browser | `localStorage` for the page's origin |

`settings.json`, `history.json` and `themes.json` are plain JSON. Every result has a UUID v7
id, a UTC timestamp, a schema version and its raw keystroke log, so histories can be merged
across devices later without renumbering anything. (The browser keeps keystroke logs for the
latest 50 results only; the numbers are kept for all of them.) `RUNETYPE_DATA_DIR` overrides the
location.

### Your own word lists

On desktop, drop JSON files into a `words/` folder beside those files and they appear in
settings and the command palette:

```json
{ "name": "french_200", "language": "french", "words": ["le", "de", "un", "être", "et"] }
```

### Your own themes

Settings → theme → **import…** takes a theme as JSON. Three colours are a whole theme; the
rest is optional:

```json
{
  "name": "Mint",
  "light": { "bg": "#f2fbf6", "text": "#10231a", "accent": "#0f9d68" },
  "effects": { "ignition": "glow", "error": "flare", "surface": "grain" }
}
```

Use a `"dark"` section instead for a dark theme. Optional colours: `sub` (untyped text),
`error`, `error-extra`. Optional `"sound"`: `click`, `typewriter`, `thock`, `stone` or `synth`,
played when the sound setting is "theme". The bundled themes in `assets/themes/` are written the same way.

## Metrics

Five characters are one word, as on Monkeytype.

- **WPM**: correct characters in correct words, and the spaces after them, per minute ÷ 5.
- **Raw WPM**: everything typed, right or wrong.
- **Accuracy**: correct keystrokes ÷ all keystrokes. A mistake you fixed still counts.
- **Consistency**: how even your per-second raw speed was, 0–100.

## Licence

MIT, see [LICENSE](LICENSE). The bundled [JetBrains Mono](https://www.jetbrains.com/lp/mono/)
is under the SIL Open Font License 1.1 (`assets/fonts/JetBrainsMono-LICENSE.txt`). The quotes in
`assets/quotes/` are from public-domain works. Rune is MIT, © Anomaly.
