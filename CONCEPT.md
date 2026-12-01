# Typhra — Motion & Effects Concept

> [IDENTITY.md](IDENTITY.md) sits above this document and wins where the two disagree. The
> default theme (Navy) is flat and quiet, and the layout of every screen comes from the
> identity brief. What follows describes the material themes (Rune, Neon, Glass, Chrome,
> Terminal), which stay available.
>
> **Update (Dec 2026):** the `Off · Subtle · Full · Unhinged` effects levels are gone. At
> `Full` and `Unhinged` the text became hard to read, so the app broke rule 1 below. A theme now
> names its look as plain settings anyone can read and change (§4), and **Motion** sets how
> things move. The lamp caret, caret flame, error zap and word shimmer described in §3 were
> built, then removed for drawing over or beside the letters about to be typed. §3 is kept as
> the original wish list.

Most typing apps are flat text on a flat background. With the effects turned up, Typhra is **a typing app that
feels like an instrument**: the screen reacts to *how* you type, with real GPU effects, light and
spring physics. That's possible because Rune ships its own renderer, plus
[`rune-fx`](https://github.com/anomalyco/rune/tree/dev/crates/rune-fx) (glow, pulses, electricity,
fire, sparkles, shockwaves, distortion, liquid metal, plastic, mesh gradients, dither, frosted and
fluted glass) and [`rune-light`](https://github.com/anomalyco/rune/tree/dev/crates/rune-light)
(real-time point lights, soft shadows, bevels, emissive elements that light their neighbours).

---

## 1. Core idea: a reactive surface, styled by themes

Every theme shares one **motion language**: letters change state the moment you type them
("ignition"), mistakes get a distinct effect, a hidden *heat* level tracks your flow, and the
big moments (word done, test done, new PB) get bigger reactions. **What** ignition, errors and
heat look like is up to the theme (§4). One theme is the showcase, described below.

### Showcase theme "Rune": "You are the light source"

The name is a hint: **typing as inscribing runes.** This is one theme among others, not the
whole app's identity.

- Untyped text sits on the surface **unlit**: low-contrast, like engraving on stone or ink on
  dark paper. It stays readable, just quiet.
- Each correct letter **ignites**: it becomes emissive and glows softly. Typed lines cast a warm
  light onto the surface around them (rune-light emitters / GI), so the page brightens as you
  write.
- The **caret is a small lamp** that hovers just above the text. It throws a soft pool of light
  and shadow on the next few letters, so your eye is pulled forward.
- **Errors don't light up.** They flare red and crackle (`rune-fx` electric zap), then cool to a
  dull ember that stays visible until it's fixed.
- When you stop typing, the light slowly **cools** (`rune_fx::Heat`, exponential cooling). It
  never cuts off, so the screen breathes with your rhythm.

It is the theme for screenshots and the trailer, but the default theme is a calmer one (§4).

---

## 2. Design principles

1. **Readability and latency are sacred.** No effect may blur, move or cover the letters you are
   about to type. Every effect is drawn *around* the text, never *on* the next word. Keystroke →
   colour change must land on the next frame.
2. **Calm while typing, spectacular at the edges.** During a test, effects are ambient and
   rhythmic. The big moments are the start, finishing a word, finishing the test and setting a
   personal best.
3. **Flair is earned.** Effects scale with performance: speed, streak, accuracy. A clean, fast run
   *looks* different from a sloppy one, and that difference is the reward.
4. **Physical, not canned.** Motion uses springs (Rune's native model), not tweens. Things have
   weight, overshoot and settle.
5. **Always optional, and every part of it visible.** A theme's look is a set of named
   settings (§4) the user can see and change, and **Motion** (`Off · Snappy · Smooth ·
   Bouncy`, default `Smooth`) sets how things move, plus respect for the OS reduced-motion
   setting (Rune holds a static pose).

### What the typing area may and may not do

- Nothing is drawn over the current word or anything after it on the line. A glow sits only
  behind text already typed, clipped to the typed part of the active line.
- Nothing behind the text moves while you type: grain and gradients are drawn still.
- Nothing grows with speed. Heat pitches the key sounds; it no longer changes what you see.
- A UI test (`no_effect_reaches_the_letters_still_to_be_typed`) checks every theme with every
  look setting on.

---

## 3. Moment-by-moment

### Idle / home

- Background: a slow `MeshGradient` or aurora with `grain`, almost static (low GPU cost).
- The first line of words is visible and unlit. A pulse on the caret says "start typing".
- Mode bar (time / words / quote …) is a **glass pill** (frosted backdrop blur) with a
  spring-animated selection indicator (`El::matched_in_place`).

### Typing

| Event | Feedback |
| --- | --- |
| Correct key | Letter ignites (colour + glow ramp in ~60 ms). The caret lamp springs forward. |
| Incorrect key | Red flare + tiny electric zap on the letter, a small spring shake of the word, optional distortion ripple (`OneShots` pool so fast typists never queue effects) |
| Extra chars | Appear in a dim ember colour and push the word open with a spring |
| Word complete | Quick **shimmer sweep** across the word; the space glyph emits a faint pulse |
| Backspace | Light drains back out of the letter (reverse ignition) |
| Line advance | Lines slide up with a spring; the line you finished keeps glowing and fades out of the top |

**Heat / flow meter.** A hidden `Heat` value rises with sustained speed and accuracy and decays
on errors and pauses. It drives:

- caret glow radius and colour temperature (cool white → amber → neon),
- background intensity (aurora speeds up, grain sharpens),
- at very high heat (e.g. faster than your PB pace for 5+ s): **flame on the caret**
  (`rune-fx` fire, simulated mode at `Unhinged`).

One wrong key doesn't kill it; it costs a chunk of heat, so streaks feel valuable.

**Pace ghost.** Optional translucent second caret running at your PB (or a target WPM), with
motion blur, so you are literally racing your best self.

### Finish

- The typed text **collapses into the WPM number**. Letters fly into the result with shared-element
  transitions (`El::matched`) and the number rolls up like an odometer (`rune-kit::RollingText`).
- The WPM chart **draws itself in** as a glowing line; error markers pop in as small embers.
- **New personal best:** sparkle burst + shockwave from the WPM number. "Your best for this
  test." is plain text in the accent colour (the gold `LiquidMetal` badge was dropped: the
  text on it could not be read).
- A **replay** button re-runs the test from the keystroke log at 1×, 2× or 4×, with all effects,
  so it's shareable as a video/GIF (Rune can render `--video` headlessly).

### Stats

- **Keyboard heatmap** on an on-screen keyboard rendered with `rune-fx` **plastic keycaps**:
  slower / error-prone keys glow hotter. Hovering a key raises it with a spring and shows its stats.
- History table and trend charts on frosted-glass cards with soft lighting.

---

## 4. Themes are *materials*

A theme is more than a palette, but nothing in it is hidden. It is a preset of named settings,
each shown on the settings screen and changeable there. Changing one on a built-in theme makes
the user's own copy ("Rune (edited)") and leaves the preset as it was.

| Setting | Choices | What it does |
| --- | --- | --- |
| Colours | background, text, untyped, accent, error | Edited with a colour picker; a note warns when text gets hard to read |
| Background | flat · grain · gradient | Drawn still, never moving while you type |
| Typed letters | plain · glow | Glow is a soft band behind typed text, stopping at the caret |
| Mistakes | underline · ember | Always red and underlined; ember adds a faint fill under the wrong letter |
| Caret glow | plain · glow | One small fixed glow |
| Keycaps | flat · plastic | The on-screen keyboard, through `rune-fx` |
| Personal best | small · big | Small underlines the number; big adds sparks |

The presets:

| Theme | Background | Typed letters | Mistakes | Caret | Keycaps | Best |
| --- | --- | --- | --- | --- | --- | --- |
| **Navy** (default) | flat | plain | underline | plain | flat | small |
| **Slate** | flat | plain | underline | plain | flat | small |
| **Paper** | flat | plain | underline | plain | flat | small |
| **Rune** (showcase) | grain | glow | ember | glow | plastic | big |
| **Neon** | flat | glow | ember | glow | plastic | big |
| **Glass** | gradient | glow | underline | glow | plastic | big |
| **Chrome** | gradient | plain | underline | glow | plastic | big |
| **Terminal** | grain | glow | ember | glow | flat | small |

Users can also import themes as JSON, written the same way (README, "Your own themes").

---

## 5. Optional on-screen keyboard

A setting (**Show keyboard**), off by default because it pulls your eyes down. Ships in v0.1 as a
simple keyboard; the fancy material keycaps arrive with the themes in v0.2. Great for beginners
and for show:

- 3D-ish keycaps (`PlasticParams`: glossy/matte, dished), lit by the caret lamp.
- Keys depress with a spring on press; the correct next key can glow faintly in **learning
  mode**.
- Layouts: QWERTY, AZERTY, Dvorak, Colemak.

---

## 6. Sound (pairs with motion)

Key sounds matched to the theme (stone tap, thock, typewriter, synth blip). Pitch can rise
slightly with heat. An error gets a short muted thud. Sound is off by default.

---

## 7. Technical reality check

| Piece | Status in Rune today | Plan |
| --- | --- | --- |
| Springs, matched transitions, `Live` values, `RollingText`, backdrop blur | Built into Rune and `rune-kit` | Use from M3 |
| `rune-fx` effects (glow, zap, sparkles, fire, fills) | Ready; composited via `App::compositor` (see `examples/cursed-settings`, `examples/showreel`) | Spike in M1b |
| `rune-light` (lamp caret, emissive letters, soft shadows, GI) | Works as standalone passes; **not yet wired into Rune's runtime**, so the demos integrate it by hand | Spike early. If it's too hard, fake "lit" letters with `rune-fx` glow + a radial gradient under the caret, and adopt real lighting when Rune integrates it |
| Web (WebGPU) cost | Effects are WGSL shaders, so they should port, but cost is unmeasured on low-end laptops | Frame-time budget per effect level; auto-downgrade from `Full` to `Subtle` if frames drop |

**Performance budget:** typing view ≤ 4 ms GPU at `Full` on an integrated GPU at 2×. Lighting GI
(~2.3–2.7 ms on an M5 Max) is reserved for `Unhinged` / results screens; the typing view uses
direct light only (~1 ms).

---

## 8. Roadmap impact

These slot into PLAN.md's milestones:

- **M1b — FX spike (1–2 days):** ignite-on-type glow, error zap and spring caret on desktop + web.
  Measure frame time. Try a `rune-light` lamp caret by hand.
- **M3:** heat meter, word-complete shimmer, line springs, Effects setting (default `Subtle`),
  optional on-screen keyboard (plain style).
- **M4:** finish transition (text → WPM), self-drawing chart, PB burst.
- **v0.1 themes:** Slate (default) + Paper (light). The showcase Rune theme follows once the FX
  spike proves it.
- **v0.2:** Rune, Neon, Glass, Chrome, Terminal themes; keyboard heatmap; plastic keycaps; pace
  ghost.
- **v0.3:** replay + video export, sound packs.
