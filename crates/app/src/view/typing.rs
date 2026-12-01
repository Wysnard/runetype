//! The typing screen: the mode bar, three lines of words, the caret and the reset button,
//! plus the countdown and the line along the top that the page shows while a test runs.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::tok::motion;
use rune::{Cx, El, Spring, TextStyle, col, el, row, text};
use typhra_core::{CaretStyle, CharState, EffectsLevel, Funbox, Mode, Phase, QuoteLen, TestSession};

use crate::state::State;
use crate::theme::{ErrorFx, Ignition, Surface};
use crate::ui::{Look, MEASURE, RESTART};
use crate::view::keyboard;

/// Lines of text shown at once; the active line is the middle one once past the first.
pub const VISIBLE_LINES: usize = 3;
/// Room on each side of the text inside its clip, so the caret and its glow aren't cut off.
const INSET: f32 = 12.0;
/// How far a word is pushed by a wrong key before it springs back.
const SHAKE: f32 = 4.0;

/// The font epoch the widths were measured in, and the widths by character and font size.
type WidthCache = (u64, HashMap<(char, u32), f32>);

thread_local! {
    /// Advance widths per character in the test style. Keyed by Rune's font epoch, so a font
    /// or family change measures afresh.
    static WIDTHS: RefCell<WidthCache> = RefCell::new((0, HashMap::new()));
}

/// The width one character's element takes in `style`, as Rune lays it out.
fn char_width(c: char, style: TextStyle) -> f32 {
    let epoch = rune::text::font_epoch();
    WIDTHS.with_borrow_mut(|(seen, widths)| {
        if *seen != epoch {
            *seen = epoch;
            widths.clear();
        }
        *widths.entry((c, style.size.to_bits())).or_insert_with(|| {
            let mut buf = [0u8; 4];
            rune::text::measure(c.encode_utf8(&mut buf), &[], style, None).0
        })
    })
}

/// The cells of word `w` as drawn: the engine's cells, or just what was typed in zen.
fn word_width(s: &TestSession, w: usize, style: TextStyle) -> f32 {
    s.char_states(w).map(|cell| char_width(cell.ch, style)).sum()
}

/// Greedy line breaking: the index of the first word of each line. Words never split; a word
/// wider than the line gets a line of its own.
pub fn break_lines(widths: &[f32], gap: f32, max_width: f32) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut used = 0.0;
    for (i, &width) in widths.iter().enumerate() {
        if i == 0 || used + gap + width > max_width {
            starts.push(i);
            used = width;
        } else {
            used += gap + width;
        }
    }
    starts
}

/// Which line a word is on, given the line starts.
pub fn line_of(starts: &[usize], word: usize) -> usize {
    starts.partition_point(|&start| start <= word).saturating_sub(1)
}

/// Where a typist at a steady `wpm` would be after `elapsed` seconds: the word, and how many
/// characters into it (fractional; a value equal to the word's length is "on the space after
/// it"). Never past the last of the first `reach` words.
pub fn ghost_position(session: &TestSession, wpm: f64, elapsed: f64, reach: usize) -> (usize, f64) {
    let mut left = (wpm * 5.0 / 60.0 * elapsed).max(0.0);
    let last = reach.min(session.words.len()).saturating_sub(1);
    for w in 0..=last {
        // A word and the space after it.
        let span = session.words[w].len() as f64 + 1.0;
        if left < span || w == last {
            return (w, left.min(session.words[w].len() as f64));
        }
        left -= span;
    }
    (0, 0.0)
}

/// The first line to show so the active line sits in the middle once past the first line.
pub fn top_line(active: usize) -> usize {
    active.saturating_sub(1)
}

fn mode_bar(s: &State, look: &Look) -> El {
    let settings = &s.settings;
    let family = settings.mode.family();
    let mut bar = look
        .pill()
        .key("mode-bar")
        .role("toolbar")
        .label("Test mode")
        .child(
            look.toggle_chip("opt-punctuation", "punctuation", settings.punctuation)
                .on_press(|s: &mut State| s.update_settings(|x| x.punctuation = !x.punctuation)),
        )
        .child(
            look.toggle_chip("opt-numbers", "numbers", settings.numbers)
                .on_press(|s: &mut State| s.update_settings(|x| x.numbers = !x.numbers)),
        )
        .child(look.rule());
    for name in ["time", "words", "quote", "zen", "custom"] {
        bar = bar.child(look.choice("mode", format!("mode-{name}"), name, family == name).checked(family == name).on_press(
            move |s: &mut State| {
                let mode = s.settings.mode_for_family(name);
                s.update_settings(|x| x.set_mode(mode));
            },
        ));
    }
    let pick = |mode: Mode| move |s: &mut State| s.update_settings(|x| x.set_mode(mode));
    match settings.mode {
        Mode::Time(current) => {
            bar = bar.child(look.rule());
            for secs in Mode::TIMES {
                bar = bar.child(
                    look.choice("param", format!("time-{secs}"), &secs.to_string(), secs == current).on_press(pick(Mode::Time(secs))),
                );
            }
        }
        Mode::Words(current) => {
            bar = bar.child(look.rule());
            for count in Mode::WORD_COUNTS {
                bar = bar.child(
                    look.choice("param", format!("words-{count}"), &count.to_string(), count == current).on_press(pick(Mode::Words(count))),
                );
            }
        }
        Mode::Quote(current) => {
            bar = bar.child(look.rule());
            for len in QuoteLen::ALL {
                bar = bar.child(
                    look.choice("param", format!("quote-{}", len.label()), len.label(), len == current).on_press(pick(Mode::Quote(len))),
                );
            }
        }
        Mode::Custom => {
            bar = bar
                .child(look.rule())
                .child(look.chip("custom-edit", "change text", false).on_press_tx(crate::view::dialogs::open_custom_text));
        }
        Mode::Zen => {}
    }
    bar
}

/// Shown in place of the mode bar while a replay runs: its speed, and how to leave.
fn replay_bar(s: &State, look: &Look) -> El {
    let speed = s.replay.as_ref().map_or(1.0, |r| r.speed);
    let mut bar = look
        .pill()
        .key("replay-bar")
        .role("toolbar")
        .label("Replay")
        .child(text("replay").font(look.ui(14.0)).color(look.t.accent).px(8.0))
        .child(look.rule());
    for option in crate::replay::SPEEDS {
        bar = bar.child(
            look.chip(format!("replay-{option:.0}x"), &format!("{option:.0}×"), option == speed)
                .on_press(move |s: &mut State| crate::replay::set_speed(s, option)),
        );
    }
    bar.child(look.rule()).child(look.chip("replay-stop", "back to result", false).on_press(crate::replay::stop))
}

/// The countdown, top left: seconds left in a time test, words left otherwise, words typed
/// in zen. The only number on the typing screen, unless live speed is switched on. They are
/// `LiveText`s: `poll` updates them every frame of a running test without the view rebuilding.
pub fn clock(s: &State, look: &Look) -> El {
    let running = s.session.phase != Phase::Idle;
    let big = look.numeral(56.0);
    let mut stats = row().key("live").items_end().gap(20.0).opacity(if running { 1.0 } else { 0.0 });
    // The placeholder reserves the widest value, so the numbers never shift their neighbours.
    let timer_room = match s.session.mode {
        Mode::Zen => "0000".to_owned(),
        _ => "000".to_owned(),
    };
    stats = stats.child(text(timer_room).key("timer").label("Timer").font(big).color(look.t.text).live_text(&s.timer_text));
    if s.settings.show_live_wpm {
        let wpm = text("000").key("live-wpm").label("Words per minute").font(big).color(look.t.sub).live_text(&s.wpm_text);
        stats = stats.child(wpm);
    }
    stats
}

/// The thin line along the top edge: time used in a time test, text done otherwise. Zen has
/// no end, so it has no line. Off unless the progress bar setting is on.
pub fn time_line(s: &State, look: &Look) -> El {
    let session = &s.session;
    let shown = s.settings.show_progress_bar
        && s.screen == crate::state::Screen::Typing
        && session.phase == Phase::Running
        && session.mode != Mode::Zen;
    let now = s.replay.as_ref().map_or(s.clock, |replay| replay.time(s.clock));
    let done = if shown { session.progress(now).clamp(0.0, 1.0) as f32 } else { 0.0 };
    el().key("time-line")
        .absolute(0.0, 0.0)
        .w_frac(done)
        .h(4.0)
        .fill(look.t.accent)
        .opacity(if shown { 1.0 } else { 0.0 })
        .motion(look.spring(Spring::new(0.12, 0.0)))
        .inert()
}

/// The reset button under the passage: it starts the next test (new words). The first Tab
/// focuses it and Enter presses it.
/// While a test runs it is hidden until Tab brings it up.
fn restart_button(s: &State, look: &Look) -> El {
    let focused = s.has_focus;
    let shown = s.tab_armed || focused || !s.chrome_hidden;
    let button = look
        .tab_stop(row())
        .key("reset")
        .role("button")
        .label("Next test")
        .size(40.0, 40.0)
        .center()
        .radius(8.0)
        .cursor(rune::Cursor::Pointer)
        .hover_fill(look.t.text.alpha(0.06))
        .on_press_tx(|s: &mut State, tx| {
            s.new_test();
            tx.blur();
        })
        .child(rune::icon(&RESTART, 20.0).color(look.t.sub));
    if shown { button.opacity(1.0) } else { button.opacity(0.0).inert() }
}

fn cell_color(state: CharState, look: &Look, blind: bool) -> rune::Color {
    let t = &look.t;
    match state {
        CharState::Untyped | CharState::Missed => t.sub,
        CharState::Correct => t.text,
        CharState::Incorrect if blind => t.text,
        CharState::Extra if blind => t.text,
        CharState::Incorrect => t.error,
        CharState::Extra => t.error_extra,
    }
}

/// Where the caret goes: the laid-out position of the cell under the cursor, read back from
/// Rune's layout so it is the real glyph position in whatever font is chosen. `estimate` is
/// the same position from measured widths, used until the first layout exists.
fn caret_target(s: &State, cx: &Cx<State>, estimate: [f32; 2]) -> [f32; 2] {
    let session = &s.session;
    let w = session.cursor.word;
    let cells = session.words[w].len().max(session.input[w].len());
    let Some(origin) = cx.layout("words") else { return estimate };
    let (key, trailing) = if session.cursor.ch < cells {
        (format!("{w}:{}", session.cursor.ch), false)
    } else if cells > 0 {
        (format!("{w}:{}", cells - 1), true)
    } else {
        (format!("w{w}"), false)
    };
    match cx.layout_in("words", &key) {
        Some([x, y, width, _]) => [x - origin[0] + if trailing { width } else { 0.0 }, y - origin[1]],
        None => estimate,
    }
}

fn caret(s: &State, look: &Look, [x, y]: [f32; 2], cell_width: f32) -> El {
    let t = &look.t;
    let size = look.test.size;
    let line = look.test.line_px();
    let heat = s.heat.level(s.clock);
    let (w, h, dx, dy, radius, alpha) = match s.settings.caret {
        CaretStyle::Line => (2.5, size * 1.15, -1.5, (line - size * 1.15) / 2.0, 1.25, 1.0),
        CaretStyle::Block => (cell_width, size * 1.2, 0.0, (line - size * 1.2) / 2.0, 3.0, 0.35),
        CaretStyle::Underline => (cell_width, 2.5, 0.0, line - (line - size) / 2.0 + 1.0, 1.25, 1.0),
    };
    let mut caret = el()
        .key("caret")
        .size(w, h)
        .radius(radius)
        .fill(t.accent.alpha(alpha))
        .absolute(x + dx, y + dy)
        .motion(look.spring(Spring::new(0.14, 0.12)));
    if look.effects >= EffectsLevel::Subtle {
        // Heat changes the caret's glow: barely there when cold, a soft pool of light when hot.
        let glow = match look.effects {
            EffectsLevel::Subtle => 4.0 + 6.0 * heat,
            EffectsLevel::Full => 8.0 + 16.0 * heat,
            _ => 10.0 + 26.0 * heat,
        };
        caret = caret.shadow(0.0, glow, t.accent.alpha(0.25 + 0.45 * heat));
    }
    if s.session.phase == Phase::Idle && look.effects != EffectsLevel::Off {
        // A slow pulse says "start typing".
        caret = caret.looping(rune::LoopSpec::opacity(1.1, 0.0, 0.25, 1.0));
    }
    caret
}

/// GPU light at `Full` and above, as effect slots for the compositor (`gfx`): a glow on the
/// caret that swells with heat, a trail of light behind the typed part of the line on glowing
/// themes, and at `Unhinged` a flame on a hot caret. All of it is drawn under the text, never
/// over it: no effect may blur or cover the letters about to be typed.
fn light(s: &State, look: &Look, [x, y]: [f32; 2]) -> Vec<El> {
    if look.effects < EffectsLevel::Full {
        return Vec::new();
    }
    let t = &look.t;
    let heat = s.heat.level(s.clock);
    let size = look.test.size;
    let line = look.test.line_px();
    let loud = if look.effects == EffectsLevel::Unhinged { 1.5 } else { 1.0 };
    let glows = t.ignition == Ignition::Glow;
    let follow = look.spring(Spring::new(0.14, 0.12));
    let top = y + (line - size * 1.15) / 2.0;
    if glows && look.effects == EffectsLevel::Unhinged && crate::gfx::lamp_supported() && s.overlay == crate::state::Overlay::None {
        // "You are the light source": a real lamp over the caret, lighting the page and the
        // text under it. It replaces the glow layers for the frame. Not while a dialog or the
        // palette is open: the lighting pass draws all text as one layer above every surface,
        // so text under an overlay would show through it.
        return vec![crate::gfx::lamp(t.accent, 0.6 + 1.1 * heat).key("lamp").absolute(x - 1.5, top).size(2.5, size * 1.15).motion(follow)];
    }
    let mut out = Vec::new();
    if glows && x > INSET + 4.0 && s.session.phase != Phase::Idle {
        // The typed part of the active line lights the page around it.
        out.push(
            crate::gfx::glow(t.accent, (0.05 + 0.12 * heat) * loud)
                .key("trail")
                .absolute(INSET, top + size * 0.2)
                .size(x - INSET, size * 0.75)
                .radius(size * 0.35)
                .motion(follow),
        );
    }
    let strength = if glows { 0.3 + 0.45 * heat } else { 0.15 + 0.3 * heat };
    out.push(
        crate::gfx::glow(t.accent, strength * loud).key("lamp").absolute(x - 1.5, top).size(2.5, size * 1.15).radius(1.25).motion(follow),
    );
    if look.effects == EffectsLevel::Unhinged && heat > 0.55 {
        // Faster than your own flow for a while: the caret catches fire.
        out.push(
            crate::gfx::fire(t.accent, (heat - 0.55) / 0.45)
                .key("flame")
                .absolute(x - 5.0, top - 2.0)
                .size(10.0, 6.0)
                .motion(follow)
                .transition(rune::Transition::opacity()),
        );
    }
    out
}

fn word(s: &State, look: &Look, w: usize, hide: bool) -> El {
    let session = &s.session;
    let blind = s.settings.blind;
    let mut word = row().key(format!("w{w}")).h(look.test.line_px()).center_y().motion(look.spring(motion::POP));
    if hide {
        // The hidden-words toy keeps the layout and hides the ink.
        word = word.opacity(0.0);
    }
    for (j, cell) in session.char_states(w).enumerate() {
        let mut glyph = text(cell.ch.to_string()).key(format!("{w}:{j}")).font(look.test).color(cell_color(cell.state, look, blind));
        if cell.state == CharState::Incorrect && !blind {
            // A mistake is underlined as well as coloured, so it never rests on colour alone.
            glyph = glyph.border_sides([0.0, 0.0, 2.0, 0.0], look.t.error);
        }
        if cell.state == CharState::Correct && look.effects == EffectsLevel::Unhinged {
            // Under the lamp, typed letters light the page around them.
            glyph = glyph.mark(crate::gfx::TYPED);
        }
        if look.effects >= EffectsLevel::Full && look.t.error_fx == ErrorFx::Flare && cell.state == CharState::Incorrect && !blind {
            // An ember under a wrong letter that stays until it is fixed.
            glyph = glyph.radius(4.0).fill(look.t.error.alpha(0.16));
        }
        word = word.child(glyph);
    }
    if look.effects >= EffectsLevel::Full && !blind {
        if let Some((_, cell, at)) = s.zap.filter(|zap| zap.0 == w) {
            // A crackle around the letter that was missed.
            let before: f32 = session.char_states(w).take(cell).map(|c| char_width(c.ch, look.test)).sum();
            let width = session.char_states(w).nth(cell).map_or(look.test.size * 0.6, |c| char_width(c.ch, look.test));
            let line = look.test.line_px();
            word =
                word.child(crate::gfx::zap(look.t.error, at).key("zap").absolute(before, line * 0.14).size(width, line * 0.72).radius(4.0));
        }
        if s.flash.is_some_and(|flash| flash.0 == w) {
            // A finished word flashes once as you leave it.
            word = word.child(
                crate::gfx::glow(look.t.accent, 0.5)
                    .key("flash")
                    .pin(Some(0.0), Some(look.test.line_px() * 0.3), Some(0.0), Some(look.test.line_px() * 0.3))
                    .radius(6.0)
                    .transition(rune::Transition::opacity())
                    .transition_motion(Spring::new(0.06, 0.0), Spring::new(0.35, 0.0)),
            );
        }
    }
    // A word left behind with mistakes in it stays underlined, so it is easy to find again.
    let passed = w < session.submitted();
    if passed && !blind && session.word_has_error(w) {
        word = word.border_sides([0.0, 0.0, 2.0, 0.0], look.t.error.alpha(0.85));
    }
    if let Some(shake) = s.shake.filter(|shake| shake.word == w) {
        word = word.offset(if shake.left { -SHAKE } else { SHAKE }, 0.0);
    }
    word
}

/// The three lines of words and the caret.
fn words(s: &State, cx: &mut Cx<State>, look: &Look, available: f32) -> El {
    let session = &s.session;
    let style = look.test;
    let line_h = style.line_px();
    let gap = char_width(' ', style).max(style.size * 0.3).round();
    let width = (available - 2.0 * INSET).clamp(200.0, MEASURE);

    // Break every word up to a few lines past the cursor. Past words keep their widths, so
    // earlier lines never reflow under the typist.
    let reach = (session.cursor.word + 90).min(session.words.len());
    let widths: Vec<f32> = (0..reach).map(|w| word_width(session, w, style)).collect();
    let starts = break_lines(&widths, gap, width);
    let active = line_of(&starts, session.cursor.word);
    let top = top_line(active);
    let line_end = |line: usize| starts.get(line + 1).copied().unwrap_or(reach);

    let hidden_words = s.settings.funbox == Funbox::Hidden;
    let block_size = (width + 2.0 * INSET, line_h * VISIBLE_LINES as f32);
    // One line above and below the visible three are built too, so a line slides in and out
    // through the clip on a spring instead of popping.
    let first = top.saturating_sub(1);
    let last = (top + VISIBLE_LINES).min(starts.len().saturating_sub(1));
    let mut lines = Vec::new();
    for line in first..=last {
        if line >= starts.len() {
            break;
        }
        let y = (line as f32 - top as f32) * line_h;
        let mut line_el = row().key(format!("l{line}")).absolute(INSET, y).h(line_h).gap(gap).motion(look.spring(Spring::new(0.28, 0.0)));
        for w in starts[line]..line_end(line) {
            let hide = hidden_words && (w < session.cursor.word || line > active);
            line_el = line_el.child(word(s, look, w, hide));
        }
        lines.push(line_el);
    }

    // The caret's position from measured widths, then from the real layout once it exists.
    let w = session.cursor.word;
    let before_words: f32 = (starts[active]..w).map(|i| widths[i] + gap).sum();
    let before_chars: f32 = session.char_states(w).take(session.cursor.ch).map(|cell| char_width(cell.ch, style)).sum();
    let estimate = [INSET + before_words + before_chars, (active - top) as f32 * line_h];
    let at = caret_target(s, cx, estimate);
    let under = session.char_states(w).nth(session.cursor.ch).map_or(' ', |cell| cell.ch);
    let cell_width = char_width(if under == ' ' { 'n' } else { under }, style);

    // The pace ghost: where your best run of this test would be by now.
    let mut ghost = None;
    if let (Some(wpm), Phase::Running, true) = (s.ghost_wpm(), session.phase, s.replay.is_none()) {
        let (gw, into) = ghost_position(session, wpm, session.elapsed(s.clock), reach);
        let line = line_of(&starts, gw);
        if (top..top + VISIBLE_LINES).contains(&line) {
            let before: f32 = (starts[line]..gw).map(|i| widths[i] + gap).sum();
            let chars = &session.words[gw].chars;
            let whole = into.floor() as usize;
            let mut within: f32 = chars.iter().take(whole).map(|c| char_width(*c, style)).sum();
            // Part-way through a character (or the space after the word), move proportionally.
            let next = chars.get(whole).map_or(gap, |c| char_width(*c, style));
            within += next * (into - whole as f64) as f32;
            let size = style.size;
            ghost = Some(
                el().key("ghost")
                    .size(2.5, size * 1.15)
                    .radius(1.25)
                    .fill(look.t.text.alpha(0.28))
                    .absolute(INSET + before + within - 1.5, (line - top) as f32 * line_h + (line_h - size * 1.15) / 2.0)
                    .motion(look.spring(Spring::new(0.12, 0.0)))
                    .inert(),
            );
        }
    }

    // The lines are clipped to three; the light under them and the caret over them are not,
    // so a glow near the first line fades out naturally instead of being cut off.
    let mut block = el().key("words").size(block_size.0, block_size.1);
    if session.phase != Phase::Finished {
        block = block.children(light(s, look, at));
    }
    block = block.child(el().key("lines").size(block_size.0, block_size.1).clip_soft(0.0).children(lines));
    if let Some(ghost) = ghost {
        block = block.child(ghost);
    }
    if session.phase != Phase::Finished {
        block = block.child(caret(s, look, at, cell_width));
    }
    if s.settings.funbox == Funbox::UpsideDown {
        // Turned half a circle about its centre, caret and all. Layout, and so the caret's
        // measured position inside the block, is untouched: only the drawing turns.
        block = block.rotate(std::f32::consts::PI);
    }
    block
}

/// The page background: flat, or the theme's surface at higher effects levels.
pub fn surface(s: &State, look: &Look) -> El {
    let t = &look.t;
    let base = el().key("surface").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
    if look.effects < EffectsLevel::Full {
        return base;
    }
    let heat = s.heat.level(s.clock);
    match t.surface {
        Surface::Flat => base,
        // Fine film grain, a little livelier as the page heats up.
        Surface::Grain => base.child(crate::gfx::grain(0.045 + 0.03 * heat).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
        // A slow mesh gradient in the theme's colours. It drifts while you type and holds
        // still when you stop.
        Surface::Gradient => base.child(crate::gfx::mesh(heat).key("mesh").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
    }
}

pub fn view(s: &State, cx: &mut Cx<State>, look: &Look) -> El {
    let hidden = s.chrome_hidden;
    let available = cx.layout_size("stage").map_or(960.0, |[w, _]| w) - 2.0 * (look.gutter - INSET);
    let fade = |e: El| if hidden { e.opacity(0.0).inert() } else { e.opacity(1.0) };

    // The mode bar, the passage and the controls under it are all centred on the page.
    let body = col().key("typing").w_full().grow(1.0).justify_center().gap(40.0).pb(48.0);
    let mut bar = if s.replay.is_some() { replay_bar(s, look) } else { fade(mode_bar(s, look)) };
    let mut column = if s.came_from == crate::state::Screen::Results && look.effects != EffectsLevel::Off {
        bar = bar.transition(rune::Transition::opacity()).transition_motion(Spring::new(0.14, 0.0), Spring::NONE).enter_in_instant();
        body.transition(rune::Transition::asymmetric(rune::Transition::none(), rune::Transition::opacity()))
            .transition_motion(Spring::NONE, Spring::new(0.11, 0.0))
    } else {
        look.screen(body)
    };
    column = column.child(bar.self_center());
    let mut text_block = col().gap(6.0).px(look.gutter - INSET).child(words(s, cx, look, available));
    if let Some(source) = s.quote_source.as_deref() {
        text_block = text_block.child(text(format!("— {source}")).font(look.ui(14.0)).color(look.t.sub).px(INSET).pt(6.0));
    }
    column = column.child(text_block.self_center());
    if s.replay.is_none() {
        column = column.child(restart_button(s, look).self_center());
    }
    if s.settings.show_keyboard {
        column = column.child(keyboard::view(s, look, keyboard::Mode::Typing).self_center());
    }
    col().key("stage").w_full().grow(1.0).min_h(0.0).child(column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fill_a_line_then_wrap() {
        // Three 40-wide words and a 10 gap fit 140; a fourth does not.
        assert_eq!(break_lines(&[40.0; 7], 10.0, 140.0), [0, 3, 6]);
        assert_eq!(break_lines(&[40.0; 3], 10.0, 140.0), [0]);
        assert!(break_lines(&[], 10.0, 140.0).is_empty());
    }

    #[test]
    fn a_word_wider_than_the_line_gets_its_own() {
        assert_eq!(break_lines(&[20.0, 500.0, 20.0], 10.0, 100.0), [0, 1, 2]);
    }

    #[test]
    fn line_of_finds_the_line_holding_a_word() {
        let starts = [0, 3, 6];
        assert_eq!([0, 2, 3, 5, 6, 9].map(|w| line_of(&starts, w)), [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    fn the_ghost_advances_five_characters_a_second_at_sixty_wpm() {
        let session = TestSession::text(typhra_core::Mode::Custom, "abc de fghij", Default::default());
        let at = |secs: f64| ghost_position(&session, 60.0, secs, 3);
        assert_eq!(at(0.0), (0, 0.0));
        assert_eq!(at(0.4), (0, 2.0));
        // "abc" and its space are four characters: 0.8 s in, the ghost starts the second word.
        assert_eq!(at(0.8), (1, 0.0));
        assert_eq!(at(1.0), (1, 1.0));
        assert_eq!(at(1.5), (2, 0.5));
        // It stops at the end of the last word instead of running off the text.
        assert_eq!(at(60.0), (2, 5.0));
        // Only the first `reach` words exist as far as the view is concerned.
        assert_eq!(ghost_position(&session, 60.0, 60.0, 1), (0, 3.0));
    }

    #[test]
    fn the_active_line_sits_in_the_middle_after_the_first() {
        assert_eq!([0, 1, 2, 7].map(top_line), [0, 0, 1, 6]);
    }
}
