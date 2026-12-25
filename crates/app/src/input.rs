//! Keys and time: the window's `on_key` and the per-frame `poll`.
//!
//! Nothing on the typing screen takes keyboard focus, so every key the OS delivers arrives
//! here first and typed text goes straight into the engine. Rune sends typed characters as
//! `Key::Text`, already resolved through the keyboard layout, dead keys and the input method,
//! so there is no layout handling of our own.

use std::time::Duration;

use rune::{Key, KeyEvent, Tx};
use typhra_core::{Key as TestKey, Mode, Phase};

use crate::keys;
use crate::sound::Tap;
use crate::state::{Overlay, Screen, Shake, State};
use crate::{fonts, palette, replay};

/// How often a running test is polled: fine enough that a time test ends within a frame or
/// two of its limit and the timer never visibly lags. The end itself is computed from
/// timestamps (`TestSession::tick`), so a throttled tab that wakes late still scores exactly.
const TICK: Duration = Duration::from_millis(50);
/// How often the frame loop looks for a font that is still downloading.
const FONT_POLL: Duration = Duration::from_millis(250);
/// How long a word stays pushed aside after a wrong key before it springs back.
const SHAKE_FOR: f64 = 0.07;
/// How long the on-screen keyboard keeps a pressed key lit.
const TAP_FOR: f64 = 0.14;
/// How long a new best's burst stays out before it fades.
const CELEBRATE_FOR: f64 = 0.7;

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    s.clock = tx.clock();
    if matches!(ev.key, Key::Modifier { .. }) {
        return false;
    }
    let was_tab_armed = std::mem::take(&mut s.tab_armed);
    if was_tab_armed && ev.key == Key::Enter && s.screen == Screen::Typing && !tx.key_repeat() {
        // Enter came before focus had landed on the reset button: it means the same.
        s.new_test();
        tx.blur();
        return true;
    }
    // Tab moves through the controls. With nothing focused, the first Tab goes to the
    // reset button (or "Next test" on the results), so the next test is always Tab, Enter.
    // After that Rune's own traversal takes over: Tab on, Shift+Tab back, Enter to press.
    if ev.key == Key::Tab && s.overlay == Overlay::None && s.replay.is_none() && !s.has_focus {
        match s.screen {
            Screen::Typing => {
                // The button hides while a test runs: bring it up, then focus it.
                s.tab_armed = true;
                tx.focus_when_shown(keys::RESET, true);
                return true;
            }
            Screen::Results => {
                tx.focus(keys::NEXT_TEST, true);
                return true;
            }
            Screen::Stats | Screen::Settings => {}
        }
    }

    if s.overlay != Overlay::None {
        return overlay_key(s, ev, tx);
    }
    // App-wide chords. `is_command` is ⌘ on macOS and Ctrl elsewhere.
    if ev.is_command('p') && ev.mods.shift {
        palette::open(s, tx);
        return true;
    }
    if ev.is_command(',') {
        s.go(Screen::Settings);
        return true;
    }
    if s.replay.is_some() {
        // Any key stops a replay and goes back to the result it was replaying.
        replay::stop(s);
        return true;
    }
    if s.screen == Screen::Settings && !s.renaming_theme && settings_key(s, ev, tx) {
        return true;
    }
    match s.screen {
        Screen::Typing => typing_key(s, ev, tx),
        Screen::Results => match ev.key {
            Key::Enter | Key::Escape if !tx.key_repeat() => {
                tx.blur();
                s.new_test();
                true
            }
            _ => false,
        },
        Screen::Stats | Screen::Settings => match ev.key {
            Key::Escape if s.renaming_theme => {
                s.cancel_rename();
                tx.blur();
                true
            }
            Key::Escape => {
                s.go(Screen::Typing);
                true
            }
            _ => false,
        },
    }
}

/// Keys on the settings screen that the search field did not take (it is not focused): `/`
/// or `mod+F` goes to it, any other typing starts a search there, and Escape clears a search
/// before it leaves the screen.
fn settings_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Text(_) if ev.is_command('f') => {}
        Key::Text(_) if ev.is_command_chord() => return false,
        Key::Text(text) if text == "/" => {}
        Key::Text(text) => {
            s.settings_query = rune::TextEdit::new(format!("{}{text}", s.settings_query.text));
            s.cap_search();
        }
        Key::Escape if !s.settings_query.text.is_empty() => s.settings_query = rune::TextEdit::new(""),
        _ => return false,
    }
    tx.focus(keys::SETTINGS_SEARCH, false);
    // The list narrows in place; nothing should slide.
    tx.instant();
    true
}

fn typing_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let now = s.clock;
    if s.has_focus && matches!(ev.key, Key::Text(_) | Key::Backspace | Key::Escape) && !ev.is_command_chord() {
        // Typing takes the keyboard back from whatever Tab had reached.
        tx.blur();
    }
    match &ev.key {
        // Text typed with ⌘/Ctrl (or Alt alone off macOS) is a shortcut, not typing.
        Key::Text(_) if ev.is_command_chord() => return false,
        Key::Text(text) => {
            for c in text.chars() {
                feed(s, TestKey::Char(c), now, tx);
            }
        }
        Key::Backspace => {
            // Ctrl or Option/Alt deletes the whole word.
            let key = if ev.mods.alt || ev.mods.ctrl { TestKey::WordBackspace } else { TestKey::Backspace };
            feed(s, key, now, tx);
        }
        // With a control focused, Tab belongs to Rune's traversal.
        Key::Tab => return false,
        Key::Enter => {
            if tx.key_repeat() {
                return true;
            }
            // Zen has no end of its own: Enter (or Shift+Enter, as on Monkeytype) finishes it.
            if s.session.mode == Mode::Zen && s.session.phase == Phase::Running {
                s.session.finish(now);
            }
        }
        Key::Escape => {
            if !tx.key_repeat() {
                s.new_test();
            }
            return true;
        }
        _ => return false,
    }
    after_typing(s, tx);
    true
}

/// Applies one key to the test at test time `at`, with everything that reacts to a key: the
/// heat, the shake and zap on a mistake, the flash on a finished word, the on-screen keyboard
/// and the sound. Live typing and replay both come through here, so a replay looks and
/// sounds like the run it replays. Effects are timed on the frame clock (`s.clock`); only
/// the engine sees `at`, which during a replay is the recorded time.
pub fn feed(s: &mut State, key: TestKey, at: f64, tx: &mut Tx) {
    let now = s.clock;
    s.last_key = now;
    let level = s.heat.level(now);
    let (c, key) = match key {
        TestKey::Backspace | TestKey::WordBackspace => {
            s.session.apply(key, at);
            s.sound.key(Tap::Delete, s.sound_pack(), level);
            return;
        }
        TestKey::Space => (' ', key),
        TestKey::Char(c) => (c, key),
    };
    let logged = s.session.events.len();
    let previous = s.session.events.last().map(|e| e.t_ms);
    let word = s.session.cursor.word;
    s.session.apply(key, at);
    if s.settings.show_keyboard {
        s.tap = Some((c.to_lowercase().next().unwrap_or(c), now + TAP_FOR));
        tx.wake_after(Duration::from_secs_f64(TAP_FOR));
    }
    let Some(event) = s.session.events.get(logged).copied() else { return };
    if event.correct {
        let gap = previous.map_or(0.4, |before| f64::from(event.t_ms.saturating_sub(before)) / 1000.0);
        s.heat.on_correct(now, gap);
        s.sound.key(if c == ' ' { Tap::Space } else { Tap::Key }, s.sound_pack(), level);
    } else {
        s.heat.on_error(now);
        s.sound.key(Tap::Error, s.sound_pack(), level);
        if s.moves() && !s.settings.blind {
            let left = s.shake.is_none_or(|shake| !shake.left);
            s.shake = Some(Shake { word, until: now + SHAKE_FOR, left });
            tx.wake_after(Duration::from_secs_f64(SHAKE_FOR));
        }
    }
}

/// What every test key ends with: finish the test if that key ended it, refresh the live
/// numbers, keep the clock ticking, and pick how the change animates.
fn after_typing(s: &mut State, tx: &mut Tx) {
    if s.session.phase == Phase::Finished {
        s.complete();
    } else {
        s.refresh_live(false);
        if s.session.phase == Phase::Running {
            tx.wake_after(TICK);
        }
    }
    s.chrome_hidden = s.focused();
    if !s.moves() {
        // Colour changes only, and the caret moves without animation.
        tx.instant();
    }
}

fn overlay_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match s.overlay {
        Overlay::Palette => palette::on_key(s, ev, tx),
        Overlay::CustomText | Overlay::ThemeImport | Overlay::CustomAmount(_) => {
            if ev.key == Key::Escape {
                s.overlay = Overlay::None;
                tx.blur();
                return true;
            }
            false
        }
        Overlay::None => false,
    }
}

/// Asks for a frame when a modifier or lock key changes, so `poll` sees it. Rune sends the app no
/// key for Caps Lock, and draws nothing for one pressed on its own; without this the warning
/// would wait for the next letter, which is the one it is there to save. Browsers have no such
/// hook: `platform::on_caps_lock` does it there.
#[cfg(not(target_arch = "wasm32"))]
pub fn on_window_event(_: &mut State, ev: &rune::WindowEvent, _: &mut Tx) -> bool {
    matches!(ev, rune::WindowEvent::ModifiersChanged(_))
}

/// Runs at the start of every frame with the frame clock. Returns whether state changed in a
/// way the view must rebuild for; the live timer and WPM update without one.
pub fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    s.clock = clock;
    let mut changed = false;
    let screen = s.screen;

    if s.font_downloads.collect(tx) {
        s.fonts_dirty = true;
    }
    if s.font_downloads.pending() {
        // A fetch can't wake the window, so look again shortly.
        tx.wake_after(FONT_POLL);
    }
    if s.fonts_dirty {
        let stack = fonts::stack(s.font_family());
        tx.set_font_families(stack.clone(), stack);
        s.fonts_dirty = false;
        changed = true;
    }

    if s.screen == Screen::Typing && s.session.phase == Phase::Running && s.replay.is_none() {
        if s.session.tick(clock) {
            s.complete();
            changed = true;
        } else {
            s.refresh_live(false);
            tx.wake_after(TICK);
            // The ghost and a time test's line along the top move with the clock, not with
            // keys: the view places them each tick.
            changed |= s.ghost_wpm().is_some() || matches!(s.session.mode, Mode::Time(_));
        }
    }

    let caps_lock = tx.key_modifier_state().caps_lock();
    if caps_lock != s.caps_lock {
        s.caps_lock = caps_lock;
        s.caps_warning = caps_lock;
        if s.moves() {
            tx.animated();
        }
        changed = true;
    }
    if s.shake.is_some_and(|shake| clock >= shake.until) {
        s.shake = None;
        changed = true;
    }
    if s.tap.is_some_and(|(_, until)| clock >= until) {
        s.tap = None;
        changed = true;
    }
    if s.notice.as_ref().is_some_and(|(_, until)| clock >= *until) {
        s.notice = None;
        changed = true;
    } else if let Some((_, until)) = &s.notice {
        tx.wake_after(Duration::from_secs_f64((until - clock).max(0.01)));
    }

    if s.screen == Screen::Results
        && let Some(outcome) = &mut s.outcome
    {
        // A demo may have completed on a simulated clock before the window opened.
        outcome.stage_at = outcome.stage_at.min(clock);
        let progress = ((clock - outcome.stage_at) / crate::state::Outcome::BUILD_TIME).clamp(0.0, 1.0);
        match outcome.stage {
            0 if progress < 1.0 => {
                let steps = f64::from(crate::state::Outcome::BUILD_STEPS);
                let step = (steps * progress).floor() as u8;
                if step != outcome.build_step {
                    // The word chart's bars spring up as their turns come: a wake is no input,
                    // so say the motion is meant.
                    tx.animated();
                    changed = true;
                }
                outcome.build_step = step;
                let next = f64::from(step + 1) / steps;
                tx.wake_after(Duration::from_secs_f64(((next - progress) * crate::state::Outcome::BUILD_TIME).max(0.001)));
            }
            0 => {
                tx.animated();
                outcome.stage = 1;
                outcome.stage_at = clock;
                changed = true;
                tx.wake_after(Duration::from_secs_f64(CELEBRATE_FOR));
            }
            1 if clock - outcome.stage_at >= CELEBRATE_FOR => {
                tx.animated();
                outcome.stage = 2;
                changed = true;
            }
            1 => tx.wake_after(Duration::from_secs_f64((CELEBRATE_FOR - (clock - outcome.stage_at)).max(0.01))),
            _ => {}
        }
    }

    let hidden = s.focused();
    if hidden != s.chrome_hidden {
        s.chrome_hidden = hidden;
        changed = true;
    }
    if s.export_replay_at.is_some_and(|at| clock >= at) {
        // The headless copy rendering a video: the lead-in is over, start the replay.
        s.export_replay_at = None;
        replay::start(s, 1.0);
        changed = true;
    } else if let Some(at) = s.export_replay_at {
        tx.wake_after(Duration::from_secs_f64((at - clock).max(0.01)));
    }
    if s.export.is_some() {
        if let Some(video) = crate::export::poll(s) {
            // Show it in the file manager. If that can't be done, the notice says where it is.
            let _ = tx.reveal_path(video);
        }
        // Either it finished (the notice changed) or it is still going (look again soon).
        changed |= s.export.is_none();
        tx.wake_after(Duration::from_millis(400));
    }
    if replay::step(s, clock, tx) {
        changed = true;
    }
    // Keep the browser's address in step, so what is on screen can be shared and Back works.
    if s.sync_link(crate::platform::write_link) {
        // The browser refused (too many changes in a short time): try again shortly.
        tx.wake_after(Duration::from_secs(1));
    }
    if s.screen != screen && s.moves() {
        // A time test ran out, or a replay ended: no key caused it, and Rune lands a change
        // nothing asked for at once. The screens change the way they do on a key.
        tx.animated();
    }
    changed
}
