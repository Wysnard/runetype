//! The typing screen: the mode bar, three lines of words, the caret and the reset button,
//! plus the countdown and the line along the top that the page shows while a test runs.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::tok::motion;
use rune::{Color, Cursor, Cx, El, Spring, TextStyle, col, el, row, text};
use typhra_core::{CaretStyle, CharState, Counter, Funbox, Mode, Phase, QuoteLen, Settings, TestSession};

use crate::keys;
use crate::state::{Amount, State};
use crate::theme::{CaretGlow, ErrorFx, Ignition, Surface};
use crate::ui::{Look, MEASURE};
use crate::view::keyboard;

/// Lines of text shown at once; the active line is the middle one once past the first.
pub const VISIBLE_LINES: usize = 3;
/// Room on each side of the text inside its clip, so the caret and its glow aren't cut off.
const INSET: f32 = 12.0;
/// How far a word is pushed by a wrong key before it springs back.
const SHAKE: f32 = 4.0;
/// How soft the edges of the typed line's light are, in points.
const TRAIL_FADE: f32 = 14.0;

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

/// The mode families, in the order the mode bar shows them.
const FAMILIES: [&str; 5] = ["time", "words", "quote", "zen", "custom"];
/// The label of the chip that opens the custom-length dialog.
const CUSTOM: &str = "custom";
/// The custom mode's one choice.
const CHANGE_TEXT: &str = "change text";

/// The labels of a mode family's own choices, as the mode bar shows them.
fn param_labels(family: &str) -> Vec<String> {
    match family {
        "time" => Mode::TIMES.iter().map(u32::to_string).chain([CUSTOM.to_owned()]).collect(),
        "words" => Mode::WORD_COUNTS.iter().map(u32::to_string).chain([CUSTOM.to_owned()]).collect(),
        "quote" => QuoteLen::ALL.iter().map(|len| len.label().to_owned()).collect(),
        "custom" => vec![CHANGE_TEXT.to_owned()],
        _ => Vec::new(),
    }
}

/// How wide the slot for a mode's own choices is: as wide as the widest family's, measured as
/// the chips are drawn (a rule, then chips with their padding, all `gap` apart). The bar is
/// centred, so a slot that changed with the mode would move everything in it.
fn param_slot_width(look: &Look, gap: f32) -> f32 {
    let style = look.ui(14.0);
    let chip = |label: &str| rune::text::measure(label, &[], style, None).0 + 2.0 * crate::ui::CHIP_PAD;
    let widest = FAMILIES.iter().map(|family| param_labels(family).iter().map(|label| chip(label) + gap).sum::<f32>()).fold(0.0, f32::max);
    // Room for the rule and a point of slack, so rounding never pushes the last chip out.
    (crate::ui::RULE_WIDTH + widest + 1.0).ceil()
}

fn mode_bar(s: &State, look: &Look) -> El {
    let settings = &s.settings;
    let family = settings.mode.family();
    let generated = settings.mode.generated();
    let mut bar = look
        .pill()
        .key(keys::MODE_BAR)
        .role("toolbar")
        .label("Test mode")
        .child(decoration(look, keys::OPT_PUNCTUATION, "punctuation", settings.punctuation, generated, |x| &mut x.punctuation))
        .child(decoration(look, keys::OPT_CAPITALS, "capitals", settings.capitals, generated, |x| &mut x.capitals))
        .child(decoration(look, keys::OPT_NUMBERS, "numbers", settings.numbers, generated, |x| &mut x.numbers))
        .child(look.rule());
    for name in FAMILIES {
        bar = bar.child(look.choice(keys::MODE_GROUP, keys::mode(name), name, family == name).checked(family == name).on_press(
            move |s: &mut State| {
                let mode = s.settings.mode_for_family(name);
                s.update_settings(|x| x.set_mode(mode));
            },
        ));
    }
    bar.child(params(s, look))
}

/// One of the toggles for what the generator adds to the words. A quote or a custom text is
/// typed exactly as written, so there the toggle is dimmed, reads as off and can't be pressed;
/// the setting itself is kept for the next time or words test.
fn decoration(look: &Look, key: &'static str, label: &str, on: bool, generated: bool, field: fn(&mut Settings) -> &mut bool) -> El {
    if !generated {
        return look.toggle_chip(key, label, false).disabled(true).opacity(0.4).cursor(Cursor::Default).hover_fill(Color::TRANSPARENT);
    }
    look.toggle_chip(key, label, on).on_press(move |s: &mut State| {
        s.update_settings(|x| {
            let value = field(x);
            *value = !*value;
        })
    })
}

/// A mode's own choices (its lengths, or changing the custom text), in a slot of one width
/// whatever the mode, so the bar holds still when the mode changes.
fn params(s: &State, look: &Look) -> El {
    let gap = crate::ui::PILL_GAP;
    let mut slot = row().key(keys::PARAMS).w(param_slot_width(look, gap)).gap(gap).center_y();
    let pick = |mode: Mode| move |s: &mut State| s.update_settings(|x| x.set_mode(mode));
    let custom = |amount: Amount, selected: bool| {
        look.choice(keys::PARAM_GROUP, keys::custom_amount(amount.family()), CUSTOM, selected)
            .on_press_tx(move |s: &mut State, tx| crate::view::dialogs::open_custom_amount(s, tx, amount))
    };
    match s.settings.mode {
        Mode::Time(current) => {
            slot = slot.child(look.rule());
            for secs in Mode::TIMES {
                slot = slot.child(
                    look.choice(keys::PARAM_GROUP, keys::time(secs), &secs.to_string(), secs == current).on_press(pick(Mode::Time(secs))),
                );
            }
            slot = slot.child(custom(Amount::Time, !Mode::TIMES.contains(&current)));
        }
        Mode::Words(current) => {
            slot = slot.child(look.rule());
            for count in Mode::WORD_COUNTS {
                slot = slot.child(
                    look.choice(keys::PARAM_GROUP, keys::words(count), &count.to_string(), count == current)
                        .on_press(pick(Mode::Words(count))),
                );
            }
            slot = slot.child(custom(Amount::Words, !Mode::WORD_COUNTS.contains(&current)));
        }
        Mode::Quote(current) => {
            slot = slot.child(look.rule());
            for len in QuoteLen::ALL {
                slot = slot.child(
                    look.choice(keys::PARAM_GROUP, keys::quote(len.label()), len.label(), len == current).on_press(pick(Mode::Quote(len))),
                );
            }
        }
        Mode::Custom => {
            slot = slot
                .child(look.rule())
                .child(look.chip(keys::CUSTOM_EDIT, CHANGE_TEXT, false).on_press_tx(crate::view::dialogs::open_custom_text));
        }
        Mode::Zen => {}
    }
    slot
}

/// Shown in place of the mode bar while a replay runs: its speed, and how to leave.
fn replay_bar(s: &State, look: &Look) -> El {
    let speed = s.replay.as_ref().map_or(1.0, |r| r.speed);
    let mut bar = look
        .pill()
        .key(keys::REPLAY_BAR)
        .role("toolbar")
        .label("Replay")
        .child(text("replay").font(look.ui(14.0)).color(look.t.accent).px(8.0))
        .child(look.rule());
    for option in crate::replay::SPEEDS {
        bar = bar.child(
            look.chip(keys::replay_speed(option), &format!("{option:.0}×"), option == speed)
                .on_press(move |s: &mut State| crate::replay::set_speed(s, option)),
        );
    }
    bar.child(look.rule()).child(
        look.icon_button(s, keys::REPLAY_STOP, &crate::icons::BACK, "Back to the result", look.t.sub, (32.0, 18.0))
            .on_press(crate::replay::stop),
    )
}

/// The `above` counter: the countdown just over the first line of the passage, in the
/// passage's font and the accent colour, with live speed beside it when that is on. It keeps
/// its room while idle, so the passage doesn't move when a test starts. They are `LiveText`s:
/// `poll` updates them every frame of a running test without the view rebuilding.
fn clock(s: &State, look: &Look) -> El {
    let running = s.session.phase != Phase::Idle;
    let size = (look.test.size * 1.15).round();
    let style = TextStyle::new(size, 500.0).mono().features("'tnum' 1").lh((size * 1.3).round());
    let mut stats = row()
        .key(keys::LIVE)
        .px(INSET)
        .gap(size * 0.9)
        .opacity(if running { 1.0 } else { 0.0 })
        .motion(look.spring(Spring::new(0.18, 0.0)));
    stats = stats.child(text(timer_room(s)).key(keys::TIMER).label("Timer").font(style).color(look.t.accent).live_text(&s.timer_text));
    if s.settings.show_live_wpm {
        let wpm =
            text("000").key(keys::LIVE_WPM).label("Words per minute").font(style).color(look.t.accent.alpha(0.55)).live_text(&s.wpm_text);
        stats = stats.child(wpm);
    }
    stats
}

/// A placeholder as wide as the countdown can get in this test, so the number never shifts
/// its neighbours as it counts.
fn timer_room(s: &State) -> String {
    let most = match s.session.mode {
        Mode::Time(secs) => secs as usize,
        Mode::Zen => 9999,
        _ => s.session.words.len(),
    };
    "0".repeat(most.max(1).to_string().len())
}

/// What the countdown counts, in two short lines.
fn timer_meaning(mode: Mode) -> [&'static str; 2] {
    match mode {
        Mode::Time(_) => ["seconds", "left"],
        Mode::Zen => ["words", "typed"],
        _ => ["words", "left"],
    }
}

/// How far the page's bottom edge is from the content above it, so the counters line up with
/// the side margins.
const FOOT: f32 = 44.0;

/// The `poster` and `corner` counters: the countdown big at the bottom right with what it
/// counts beside it, and live speed (when on) at the bottom left. Drawn under the passage,
/// so on a small window the text stays on top. None with the `above` counter.
pub fn counter(s: &State, look: &Look, page: [f32; 2]) -> Option<El> {
    let style = s.settings.counter;
    if style == Counter::Above || s.screen != crate::state::Screen::Typing {
        return None;
    }
    let running = s.session.phase != Phase::Idle;
    let [width, height] = page;
    let poster = style == Counter::Poster;
    // Sized to the page, so it keeps its weight on a big window and stays clear of the
    // passage on a small one. The on-screen keyboard takes the room under the passage, so the
    // poster gives some of it back.
    let tall = if s.settings.show_keyboard { 0.3 } else { 0.5 };
    let size = if poster { (height * tall).min(width * 0.36).clamp(150.0, 440.0) } else { (height * 0.2).clamp(88.0, 160.0) };
    let numeral = TextStyle::new(size, 800.0).tracking(-0.05 * size).features("'tnum' 1").lh(size.round());
    // The poster's number runs off the bottom of the page: a fifth of it is cut, so its base
    // sits on the edge like a word printed too big for the sheet.
    let cut = if poster { size * 0.2 } else { 0.0 };
    let ink = if poster { look.t.accent } else { look.t.text };
    // The digits' own foot sits about a sixth of the line above the box's bottom.
    let digits_foot = size * 0.16;
    let label_style = look.ui_strong(if poster { 20.0 } else { 17.0 });
    let label_line = (label_style.size * 1.3).round();
    let [first, second] = timer_meaning(s.session.mode);
    let meaning = col()
        .key(keys::TIMER_MEANING)
        .items_end()
        .inert()
        .child(text(first).font(label_style).color(look.t.text).h(label_line))
        .child(text(second).font(label_style).color(look.t.text).h(label_line));
    let number =
        text(timer_room(s)).key(keys::TIMER).label("Timer").font(numeral).align(rune::Align::End).color(ink).live_text(&s.timer_text);
    let fade = |e: El| e.opacity(if running { 1.0 } else { 0.0 }).motion(look.spring(Spring::new(0.18, 0.0)));
    // The label's foot lines up with the page's bottom margin, or with the digits' foot when
    // the whole number shows.
    let meaning_lift = if poster { FOOT + cut } else { digits_foot };
    let right = row()
        .key(keys::LIVE)
        .items_end()
        .gap(if poster { 28.0 } else { 18.0 })
        .pin(None, None, Some(look.gutter - size * 0.04), Some(if poster { -cut } else { FOOT - digits_foot }))
        .child(meaning.pb(meaning_lift))
        .child(number);
    let mut layer = el().key(keys::COUNTER).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).clip_soft(0.0).inert().child(fade(right));
    if s.settings.show_live_wpm {
        let speed = col()
            .key(keys::LIVE_SPEED)
            .pin(Some(look.gutter), None, None, Some(FOOT))
            .child(
                text("000")
                    .key(keys::LIVE_WPM)
                    .label("Words per minute")
                    .font(look.numeral(60.0))
                    .color(look.t.text)
                    .live_text(&s.wpm_text),
            )
            .child(text("words a minute").font(look.ui(18.0)).color(look.t.sub));
        layer = layer.child(fade(speed));
    }
    Some(layer)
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
    el().key(keys::TIME_LINE)
        .absolute(0.0, 0.0)
        .w_frac(done)
        .h(4.0)
        .fill(look.t.accent)
        .opacity(if shown { 1.0 } else { 0.0 })
        .motion(look.spring(Spring::new(0.12, 0.0)))
        .inert()
}

/// The restart button under the passage: it starts a new test (new words). The first Tab
/// focuses it and Enter presses it. While a test runs it is hidden until Tab brings it up.
fn restart_button(s: &State, look: &Look) -> El {
    let shown = s.tab_armed || s.has_focus || !s.chrome_hidden;
    let button =
        look.icon_button(s, keys::RESET, &crate::icons::RESTART, "Restart", look.t.sub, (40.0, 20.0)).on_press_tx(|s: &mut State, tx| {
            s.new_test();
            tx.blur();
        });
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
    let Some(origin) = cx.layout(keys::WORDS) else { return estimate };
    let (key, trailing) = if session.cursor.ch < cells {
        (keys::letter(w, session.cursor.ch), false)
    } else if cells > 0 {
        (keys::letter(w, cells - 1), true)
    } else {
        (keys::word(w), false)
    };
    match cx.layout_in(keys::WORDS, &key) {
        Some([x, y, width, _]) => [x - origin[0] + if trailing { width } else { 0.0 }, y - origin[1]],
        None => estimate,
    }
}

fn caret(s: &State, look: &Look, [x, y]: [f32; 2], cell_width: f32) -> El {
    let t = &look.t;
    let size = look.test.size;
    let line = look.test.line_px();
    let (w, h, dx, dy, radius, alpha) = match s.settings.caret {
        CaretStyle::Line => (2.5, size * 1.15, -1.5, (line - size * 1.15) / 2.0, 1.25, 1.0),
        CaretStyle::Block => (cell_width, size * 1.2, 0.0, (line - size * 1.2) / 2.0, 3.0, 0.35),
        CaretStyle::Underline => (cell_width, 2.5, 0.0, line - (line - size) / 2.0 + 1.0, 1.25, 1.0),
    };
    let mut caret = el()
        .key(keys::CARET)
        .size(w, h)
        .radius(radius)
        .fill(t.accent.alpha(alpha))
        .absolute(x + dx, y + dy)
        .motion(look.spring(Spring::new(0.14, 0.12)));
    if t.caret == CaretGlow::Glow {
        // Small, soft and the same at every speed: it marks the caret without washing over
        // the letter next to it.
        caret = caret.shadow(0.0, 8.0, t.accent.alpha(0.35));
    }
    if s.session.phase == Phase::Idle && look.moves() {
        // A slow pulse says "start typing".
        caret = caret.looping(rune::LoopSpec::opacity(1.1, 0.0, 0.25, 1.0));
    }
    caret
}

/// On a theme whose typed letters glow, a soft light behind the typed part of the active
/// line. It sits in a window that is exactly that part of the line, from the left edge to the
/// caret, so the light can never reach a letter still to be typed or the line below
/// (CONCEPT.md §2). It is the same at every speed.
fn light(s: &State, look: &Look, [x, y]: [f32; 2]) -> Option<El> {
    if look.t.ignition != Ignition::Glow || s.session.phase == Phase::Idle || x <= INSET + 4.0 {
        return None;
    }
    let size = look.test.size;
    let line = look.test.line_px();
    let follow = look.spring(Spring::new(0.14, 0.12));
    // A blurred band along the middle of the line: a haze behind the typed letters that
    // fades before the window's edges, rather than a box drawn around the words.
    let band = size * 0.5;
    let glow = el()
        .key(keys::TRAIL)
        .absolute(INSET, (line - band) / 2.0)
        .size(x - INSET, band)
        .radius(band / 2.0)
        .fill(look.t.accent.alpha(0.05))
        .shadow(0.0, 16.0, look.t.accent.alpha(0.16))
        .motion(follow);
    Some(el().key(keys::TRAIL_WINDOW).absolute(0.0, y).size(x, line).clip_soft(TRAIL_FADE).motion(follow).inert().child(glow))
}

fn word(s: &State, look: &Look, w: usize, hide: bool) -> El {
    let session = &s.session;
    let blind = s.settings.blind;
    let mut word = row().key(keys::word(w)).h(look.test.line_px()).center_y().motion(look.spring(motion::POP));
    if hide {
        // The hidden-words toy keeps the layout and hides the ink.
        word = word.opacity(0.0);
    }
    for (j, cell) in session.char_states(w).enumerate() {
        let mut glyph = text(cell.ch.to_string()).key(keys::letter(w, j)).font(look.test).color(cell_color(cell.state, look, blind));
        if cell.state == CharState::Incorrect && !blind {
            // A mistake is underlined as well as coloured, so it never rests on colour alone.
            glyph = glyph.border_sides([0.0, 0.0, 2.0, 0.0], look.t.error);
        }
        if look.t.error_fx == ErrorFx::Ember && cell.state == CharState::Incorrect && !blind {
            // An ember under a wrong letter that stays until it is fixed.
            glyph = glyph.radius(4.0).fill(look.t.error.alpha(0.16));
        }
        word = word.child(glyph);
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
        let mut line_el = row().key(keys::line(line)).absolute(INSET, y).h(line_h).gap(gap).motion(look.spring(Spring::new(0.28, 0.0)));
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
                el().key(keys::GHOST)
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
    let mut block = el().key(keys::WORDS).size(block_size.0, block_size.1);
    if session.phase != Phase::Finished {
        block = block.children(light(s, look, at));
    }
    block = block.child(el().key(keys::LINES).size(block_size.0, block_size.1).clip_soft(0.0).children(lines));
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

/// The page background: the theme's surface. It holds still, so nothing behind the text
/// moves while you read it.
pub fn surface(look: &Look) -> El {
    let base = el().key(keys::SURFACE).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
    if !look.gpu {
        return base;
    }
    match look.t.surface {
        Surface::Flat => base,
        // Fine film grain.
        Surface::Grain => base.child(crate::gfx::grain(0.05).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
        // A soft mesh gradient in the theme's colours.
        Surface::Gradient => base.child(crate::gfx::mesh().key(keys::MESH).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
    }
}

pub fn view(s: &State, cx: &mut Cx<State>, look: &Look) -> El {
    let hidden = s.chrome_hidden;
    let available = cx.layout_size(keys::STAGE).map_or(960.0, |[w, _]| w) - 2.0 * (look.gutter - INSET);
    let fade = |e: El| if hidden { e.opacity(0.0).inert() } else { e.opacity(1.0) };

    // The mode bar, the passage and the controls under it are all centred on the page.
    let body = col().key(keys::TYPING).w_full().grow(1.0).justify_center().gap(40.0).pb(48.0);
    let mut bar = if s.replay.is_some() { replay_bar(s, look) } else { fade(mode_bar(s, look)) };
    let mut column = if s.came_from == crate::state::Screen::Results && look.moves() {
        bar = bar
            .transition(rune::Transition::opacity())
            .transition_motion(look.spring(Spring::new(0.14, 0.0)), Spring::NONE)
            .enter_in_instant();
        body.transition(rune::Transition::asymmetric(rune::Transition::none(), rune::Transition::opacity()))
            .transition_motion(Spring::NONE, look.spring(Spring::new(0.11, 0.0)))
    } else {
        look.screen(body)
    };
    column = column.child(bar.self_center());
    let mut text_block = col().gap(6.0).px(look.gutter - INSET);
    if s.settings.counter == Counter::Above {
        text_block = text_block.child(clock(s, look));
    }
    text_block = text_block.child(words(s, cx, look, available));
    // A quote's source sits under it. Its line is kept in every mode, so the passage and the
    // mode bar over it don't move when the mode changes.
    let source_style = look.ui(14.0);
    let source = s.quote_source.as_deref().map(|source| format!("— {source}")).unwrap_or_default();
    text_block = text_block.child(
        row().key(keys::QUOTE_SOURCE).px(INSET).pt(6.0).child(text(source).font(source_style).color(look.t.sub).h(source_style.line_px())),
    );
    column = column.child(text_block.self_center());
    if s.replay.is_none() {
        column = column.child(restart_button(s, look).self_center());
    }
    if s.settings.show_keyboard {
        column = column.child(keyboard::view(s, look, keyboard::Mode::Typing).self_center());
    }
    col().key(keys::STAGE).w_full().grow(1.0).min_h(0.0).child(column)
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
