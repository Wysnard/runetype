# Typhra — Project Plan

> This plan was written when the app was called runetype and modelled on Monkeytype's look.
> The look has since been redesigned: [IDENTITY.md](IDENTITY.md) is the reference for how the
> app looks and behaves, and wins where this plan disagrees (the default theme, restart keys,
> the results screen). The architecture and the milestones below still hold.

A minimalist typing-practice app in the spirit of [Monkeytype](https://monkeytype.com/), built
natively in Rust with the [Rune](https://github.com/anomalyco/rune) GPU-rendered UI framework.
One codebase targets desktop (macOS / Windows / Linux) and the browser (wasm + WebGPU).

> Status: v0.1.0 shipped; implemented through v0.3 (see [Implementation status](#9-implementation-status)).
> Visual & motion direction: see [CONCEPT.md](CONCEPT.md).

---

## 1. Vision

- **Feel first.** Typing must feel instant: zero perceptible latency between keypress and glyph
  colour change, a smooth spring-animated caret, and no layout jank. Rune's own renderer, Parley
  text layout and springs are the reason to pick it over a web stack.
- **Minimal by default.** One screen: words, caret, a tiny stats line. Everything else hides
  while you type and fades back in when you stop.
- **Native + web from day one.** The same Rust views run as a desktop app and in the browser.
- **Offline & private.** All results and settings are stored locally. No account required.

### Non-goals (for v1)

- Online accounts, global leaderboards, multiplayer races (planned for v1+, but data model is
  designed for it from the start — see §6).
- Mobile (Rune's iOS support is partial; revisit later).
- Pixel-perfect copy of Monkeytype's look — we borrow the *mechanics*, not the branding.

---

## 2. Feature scope

### MVP (v0.1)

| Area | Features |
| --- | --- |
| Test modes | **time** (15 / 30 / 60 / 120 s) and **words** (10 / 25 / 50 / 100) |
| Word source | Built-in English 200 / 1k word lists, random sampling with no immediate repeats |
| Typing engine | Per-char correct / incorrect / extra / missed states, backspace (incl. word-level with Ctrl/⌥+Backspace), space to advance, can't skip past a word unless "allow skip" |
| Caret | Smooth spring-animated caret (Rune `Spring`), optional block / line / underline |
| Live stats | Live WPM, timer or word counter shown above text; hidden UI while typing |
| Results screen | WPM, raw WPM, accuracy, consistency, chars (correct/incorrect/extra/missed), time; WPM-over-time line chart with error markers |
| Next test | `Tab` then `Enter` or `Esc` → a new test with new words |
| Theming | Themes via Rune `Kit::from_palette`: Slate (default, dark) and Paper (light); more material themes in v0.2 |
| Font | Monospace default, choosable font family (bundled + system fonts) and size |
| Effects | Each theme names its look (background, typed letters, mistakes, caret glow, keycaps, celebration), all editable; a **Motion** setting `Off / Snappy / Smooth / Bouncy`, default **Smooth** (see CONCEPT.md). Replaced the `Off / Subtle / Full / Unhinged` levels, which made the text hard to read. |
| Keyboard | Optional on-screen keyboard (setting, off by default) |
| Persistence | Local history of results + personal bests per mode (JSON file on desktop, `localStorage` on web) |

### v0.2 — Depth

- Punctuation and numbers toggles.
- **quote** mode (short / medium / long quotes, with source attribution).
- **zen** mode (free typing, no target text).
- Custom text mode (paste your own).
- Stats page: history table (Rune virtualised `Table`), PB per mode, WPM trend chart, accuracy trend.
- Per-key heatmap: which keys you miss most / are slowest on.
- Command palette (`Ctrl/⌘+Shift+P`) via Rune `Combobox` / `Dialog` for every setting.
- More themes; theme import from JSON (`rune::Theme::from_json`).

### v0.3 — Polish

- Sound on keypress (click / typewriter / off).
- Blind mode, "stop on error" (letter / word), confidence mode (no backspace).
- Funbox-style modifiers (e.g. mirrored, hidden words) as opt-in toys.
- Additional languages / word lists (load as data files).
- "Weak keys" practice mode: generate words biased toward your worst bigrams from the heatmap.

### Later ideas (v1+)

- Optional sync backend (accounts, cross-device history).
- Leaderboards, daily challenge with a shared seed.
- Real-time races over WebSocket.
- Code-typing mode (snippets in Rust/TS/Python with proper indentation handling).

---

## 3. Metric definitions

Using the de-facto standard (5 chars = 1 word), mirroring how Monkeytype documents its stats:

- **WPM** = (correctly typed chars in correct words, incl. spaces) / 5 / minutes.
- **Raw WPM** = all typed chars (correct + incorrect + extra) / 5 / minutes.
- **Accuracy** = correct keystrokes / total keystrokes (counting corrected errors as errors).
- **Consistency** = 100 − coefficient of variation of per-second raw WPM, mapped to 0–100.
- Per-second samples are stored so the results chart and consistency can be recomputed.

All of this lives in a pure-Rust, UI-free crate so it is exhaustively unit-tested.

---

## 4. Architecture

### Workspace layout

```
typhra/
├── Cargo.toml              # workspace, with Rune pinned to one rev
├── rune.toml               # rune dev config (hot-patch paths)
├── crates/
│   ├── core/               # typhra-core: NO Rune dependency
│   │   ├── engine.rs       #   test state machine, keystroke handling
│   │   ├── stats.rs        #   WPM / accuracy / consistency
│   │   ├── words.rs        #   word lists, generators, quotes
│   │   └── config.rs       #   settings model (serde)
│   ├── storage/            # typhra-storage: trait + native (file) and web (localStorage) impls
│   └── app/                # typhra: Rune views, theming, input wiring, entry points
│       ├── src/main.rs     #   desktop entry (rune::run)
│       ├── src/lib.rs      #   shared App + wasm entry (cdylib)
│       └── src/view/       #   typing, results, stats, settings views
├── assets/
│   ├── words/              # english_200.json, english_1k.json, ...
│   ├── quotes/
│   └── themes/             # theme JSON files
└── web/                    # index.html for the wasm build
```

### Core engine (pure Rust)

```rust
pub struct TestSession {
    pub mode: Mode,                 // Time(secs) | Words(n) | Quote(len) | Zen | Custom
    pub words: Vec<Word>,           // target words
    pub input: Vec<String>,         // typed input per word
    pub cursor: Cursor,             // (word_idx, char_idx)
    pub events: Vec<KeyEvent>,      // timestamped keystrokes (for replay & heatmap)
    pub started_at: Option<Instant>,
    pub phase: Phase,               // Idle | Running | Finished
}

impl TestSession {
    pub fn on_char(&mut self, c: char, at: Instant);
    pub fn on_backspace(&mut self, word_level: bool, at: Instant);
    pub fn on_space(&mut self, at: Instant);
    pub fn tick(&mut self, now: Instant);          // finishes time-mode tests
    pub fn char_states(&self, word: usize) -> impl Iterator<Item = CharState>;
    pub fn result(&self) -> Option<TestResult>;
}
```

Keeping the engine free of UI means: fast unit tests, property tests (e.g. "accuracy ∈ [0,100]",
"WPM never negative"), and the possibility of a TUI or server-side validation later.

### UI (Rune)

- **State**: one `App` struct holding `screen`, `TestSession`, `Settings`, `History`.
- **Input**: a focused root element using `El::on_key_any` to capture keystrokes; text goes
  straight into `TestSession`. (Spike needed: confirm IME / dead-key handling and that we get raw
  char input on both desktop and web — see §6.)
- **Rendering the words**: each word is a `row()` of per-char `text()` spans coloured by
  `CharState` (untyped / correct / incorrect / extra). Show ~3 lines with the active line kept in
  the middle; scroll lines up as the caret advances.
- **Caret**: an absolutely-positioned element whose x/y come from measured glyph positions
  (`on_layout` / `Tx::read_elements`) and animate with a `Spring`.
- **Live numbers**: `Live<f32>` / `LiveText` for timer & live WPM so the timer ticks without
  rebuilding the whole view; `rune-kit::RollingText` for the odometer-style result numbers.
- **Components**: rune-kit `Button`, `SegmentedControl` (mode picker), `Switch`, `Select`,
  `Dialog`, `Table`, `Tooltip`, `Keybind` (to render shortcuts), `Toast`.
- **Charts**: draw the WPM-over-time chart with Rune `canvas` + `Shape` / `Path`.
- **Theming**: `Kit::from_palette(PaletteSeed { bg, fg, accent })`; themes stored as JSON.

### Platform targets

| Target | How |
| --- | --- |
| Desktop | `rune::run(AppSpec::new(...))`, `rune dev` for hot-patching during development |
| Web | `cdylib` + `wasm-bindgen`, built with Rune's `scripts/web-build.sh`-style pipeline, served as static files (WebGPU, CPU canvas fallback). Deploy to GitHub Pages. |
| Headless | Rune's `--snap` / `--tree` / `--script` for screenshot & UI tests in CI |

---

## 5. Milestones

1. **M0 — Scaffold** (½ day)
   `rune new`, convert to workspace, pin Rune `dev` rev, CI (fmt, clippy, test, `rune check`).
2. **M1 — Input spike** (1 day)
   Prove keystroke capture, per-char colouring and a moving caret on desktop **and** web.
   This de-risks the whole project; if input on web is problematic we find out here.
3. **M1b — FX spike** (1–2 days)
   Ignite-on-type glow, error zap, spring caret via `rune-fx` + compositor; measure frame time on
   desktop and web; try a hand-wired `rune-light` lamp caret. See CONCEPT.md §7.
4. **M2 — Core engine** (2 days)
   `typhra-core` with time + words modes, stats, full unit/property tests.
5. **M3 — Typing screen** (2–3 days)
   Words view, line scrolling, spring caret, live stats, restart shortcuts, mode bar.
6. **M4 — Results screen** (1–2 days)
   Stats summary, WPM chart, PB detection + celebration animation.
7. **M5 — Persistence & settings** (1–2 days)
   Storage trait (file / localStorage), settings screen, themes.
8. **M6 — Web release** (1 day)
   Wasm build in CI, deploy to GitHub Pages, desktop binaries via GitHub Releases.
   → **v0.1 shipped.**
9. **M7+** — v0.2 / v0.3 features above.

---

## 6. Risks & open questions

| Risk | Mitigation |
| --- | --- |
| Rune is **pre-release**; APIs may change | Pin an exact `dev` rev; bump deliberately; keep UI thin over `core` |
| Rune does not accept PRs | File issues for blockers; work around in app code |
| Keyboard input semantics (IME, dead keys, AltGr, key repeat) on web vs native | M1 spike; test with US + international layouts |
| Measuring glyph positions for caret placement | Spike in M1; fallback: monospace font with fixed advance width |
| Wasm bundle size / WebGPU availability | Release build + `wasm-opt`; Rune draws on a CPU canvas where there is none |
| Timer accuracy in browser (throttled tabs) | Compute from timestamps, never from tick counts |

Decisions (2026-11-29):

- **Name:** Typhra (renamed from runetype on 2026-11-30). `typhra.com`, `typhra.app` and `typhra.dev` were unregistered as of 2026-11-30 (RDAP) —
  register before going public with the site.
- **Font:** monospace by default (e.g. JetBrains Mono / Roboto Mono, bundled), **user-selectable** in
  settings: bundled font list + installed system fonts (`rune::text::installed_families`,
  `Tx::set_font_families`), plus font size. The caret must be measured from real glyph positions so
  proportional fonts work too (monospace fixed-advance is only an optimisation, not an assumption).
- **Open source:** public repo, MIT licence.
- **Online mode later: yes.** So from day one results/settings are stored in a sync-friendly
  format: every result has a UUID v7 id, UTC timestamps, schema version, and the raw keystroke
  log; settings are a versioned serde document. Storage sits behind a trait so a sync backend can
  be added without touching the engine.

---

## 7. Testing strategy

- `typhra-core`: unit tests + `proptest` for the engine and stats.
- UI: Rune headless runtime tests (`Runtime::new`, `rt.find("caret")`) and `--script` replay of
  a recorded typing session, snapshotting the results screen with `--snap`.
- CI: GitHub Actions matrix (macOS, Linux, Windows) + wasm build job.

---

## 8. References

- Monkeytype (inspiration): https://monkeytype.com/ — source: https://github.com/monkeytypegame/monkeytype
- Rune: https://github.com/anomalyco/rune — see `WEB.md`, `crates/rune-kit/README.md`,
  `examples/web-hello`, `examples/odometer`, `examples/live-values`
- Rune CLI: `cargo install --git https://github.com/anomalyco/rune --rev <dev-rev> rune-cli`

---

## 9. Implementation status

What exists in the repository, against the milestones in §5. How to build, run and test it is in
[README.md](README.md).

| Milestone | State | Notes |
| --- | --- | --- |
| M0 Scaffold | done | Cargo workspace (`crates/core`, `crates/storage`, `crates/app`), Rune pinned to one `dev` rev with the matching `[patch.crates-io]` block (`rune check --pins-only` passes), `rune.toml`, CI workflow (fmt, clippy, tests on macOS / Linux / Windows, pin check, headless snapshots, wasm build). |
| M1 Input spike | done | Keys reach the engine through the window's `on_key` (nothing on the typing screen takes focus); per-character colouring; a caret placed from laid-out glyph rects (`Cx::layout_in`), proven with a proportional font in the headless UI tests. |
| M1b FX spike | done | `rune-fx` is composited through a Rune `Compositor` (`crates/app/src/gfx.rs`): glow on the caret and the typed line, an electric zap on a wrong letter, grain, sparkles and liquid gold on a personal best, a flame on a hot caret, plastic keycaps, a mesh-gradient page. The hand-wired `rune-light` lamp caret was tried and works: at `Unhinged` on a glowing theme the caret is a real point light, and typed letters are emitters that light the page around them through the GI pass. Its limits are listed below. |
| M2 Core engine | done | Time, words, quote, zen and custom modes; stats; unit tests plus `proptest` properties. |
| M3 Typing screen | done | Words view with spring line scrolling, spring caret (line / block / underline), live timer and WPM as `LiveText`, restart shortcuts, mode bar, heat, on-screen keyboard. |
| M4 Results screen | done | Summary, WPM chart with error markers that draws itself in, rolling numbers, personal-best detection and celebration. |
| M5 Persistence & settings | done | Storage trait with file and `localStorage` backends, settings screen, seven themes, theme import from JSON, font family and size. |
| M6 Web release | done, v0.1.0 shipped | The web build deploys to GitHub Pages on every push to `main` (<https://wysnard.github.io/runetype/>), after CI loads the built page in headless Chrome and types into it (`scripts/web-smoke.py`). Tagging `v*` builds macOS (arm64, x86_64), Linux and Windows binaries into a GitHub Release. CI runs the tests on macOS, Linux and Windows. |
| M7+ (v0.2 / v0.3) | done | Punctuation and numbers, quote / zen / custom modes, stats page (virtualised history table, bests, trends, key heatmap), command palette, more themes, key sounds with theme-matched packs, blind / stop-on-error / confidence modes, funbox toys, user word lists as data files, weak-keys practice, replay with video export, pace ghost, automatic effects downgrade. |

Where the implementation departs from the sketch above:

- **Timestamps are `f64` seconds, not `Instant`.** `std::time::Instant` panics on
  `wasm32-unknown-unknown`, and a plain number keeps replays and tests deterministic. The app
  passes Rune's frame clock.
- **Line breaking is the app's own**, from measured character widths, rather than flex-wrap: the
  view must know which line holds the cursor to keep it in the middle. The caret position still
  comes from Rune's layout of the real glyphs.
- **Funbox "mirrored" is "upside down".** Rune has uniform scale and rotation but no
  axis flip, so the text is turned half a circle instead of mirrored.
- **Key sounds use `cpal` on macOS and Windows.** Rune's PCM output (`AudioOutput`) only has a
  Linux backend at the pinned rev; the browser uses WebAudio.
- **Sounds are synthesised**, not sampled: no audio assets to license.
- **Replay video export runs the app itself headless.** Rune renders any app to video on a
  virtual clock, so "export video" starts a second copy of the binary with `--video` and a job
  file describing the result. It needs `ffmpeg` on PATH and Rune's `tooling` feature (on in
  debug builds and in the release workflow), and is desktop-only.
- **The `rune-light` lamp caret, the caret flame, error zaps and word flashes were removed.**
  They drew over or next to the letters about to be typed and made the text hard to read. The
  typed line's glow is now a blurred band clipped to the typed part of the line, and a UI test
  (`no_effect_reaches_the_letters_still_to_be_typed`) checks it never passes the caret.
- **GPU effects pause by themselves, for the session only.** When frames carrying GPU
  effects keep arriving late (under 40 a second for about two seconds), the theme's GPU
  effects (grain, gradient, plastic keycaps, sparkles) pause until a theme is chosen or its
  look changed; the theme is untouched.

Built from CONCEPT.md's wider wish list, with where each stops short of the description:

- **Finish flight:** the live WPM readout flies into the results headline (`El::matched`). The
  typed letters themselves do not collapse into it.
- **Frosted-glass mode bar and flying selection pill:** the pill uses `El::matched_in_place`;
  the frost (`El::backdrop_blur`) is only on where there is something behind it, a
  gradient-surface theme at `Full` or above.
- **Mesh-gradient page** on gradient-surface themes (Glass, Chrome). It and the film grain
  move only while a test is being typed, so the app still draws nothing at rest.
- **Liquid-gold personal-best badge:** flows for a few seconds, then sets.
- **Theme-matched sounds:** thock, stone and synth packs join click and typewriter, and the
  `theme` setting plays the one a theme names (`"sound"` in its JSON).
- **Word-complete shimmer** is a brief glow on the finished word, not a sweep.

Not built: hover-raised keycaps with per-key stat popovers (the heatmap shows a key's stats in a
line below instead), a separate "learning mode" (the next-key hint is always on when the
keyboard is shown), motion blur on the pace ghost, and a caret whose colour shifts with heat.

Outside the code: the reminder in §6 to register `typhra.com` / `typhra.app` before going
public is still open, and the site is public now.
