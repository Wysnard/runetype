//! Headless UI tests: the real app in a Rune `Runtime` with no window, driven by keys and
//! pointer presses on a virtual clock. They prove the input path end to end: a key reaches the
//! engine, the letter changes colour, the caret moves to the measured glyph position.

// One test binary, split by topic. This file holds the harness: the window size, the frame
// step and the helpers that build the app and drive it. Each module holds the tests for one
// part of the app:
//
// - `typing`: letters, the caret, the line scroll, backspace, effects on the typed text.
// - `results`: finishing a test, personal bests, replays, the result chart.
// - `stats`: the stats screen and its trend.
// - `settings`: the settings page and its search.
// - `palette`: the command palette and the custom-text dialog.
// - `themes`: theme settings, edited copies, renaming, import and export.
// - `navigation`: the menu, the mode bar, focus, buttons and screen transitions.
//
// Run one module with `cargo test -p typhra --test ui settings::`.

mod navigation;
mod palette;
mod results;
mod settings;
mod stats;
mod themes;
mod typing;

use rune::{Color, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use typhra::keys;
use typhra::state::{Screen, State};
use typhra::theme::Theme;
use typhra::theme::{CaretGlow, ErrorFx, Ignition, Surface, Tweak};
use typhra_core::{Mode, Motion, Phase};

pub(crate) const SIZE: (f32, f32) = (1100.0, 720.0);
pub(crate) const FRAME: f64 = 1.0 / 60.0;

pub(crate) fn app_with(setup: impl FnOnce(&mut State) + 'static) -> Runtime<State> {
    let mut rt = typhra::app()
        .init(|| {
            let mut state = State::ephemeral(42);
            setup(&mut state);
            state
        })
        .headless_runtime(SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

pub(crate) fn app() -> Runtime<State> {
    // Fixed words make assertions about specific letters possible.
    app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Custom);
            x.custom_text = "the quick brown fox jumps over the lazy dog".into();
        })
    })
}

pub(crate) fn key(rt: &mut Runtime<State>, key: Key) {
    key_with(rt, key, Mods::default());
}

pub(crate) fn key_with(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(FRAME);
}

pub(crate) fn type_text(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

pub(crate) fn settle(rt: &mut Runtime<State>, seconds: f64) {
    for _ in 0..(seconds / FRAME).ceil() as usize {
        rt.frame(FRAME);
    }
}

pub(crate) fn element(rt: &Runtime<State>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no element keyed {key:?}"))
}

pub(crate) fn has(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

pub(crate) fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("nothing to press at {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

pub(crate) fn close(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.02 && (a.g - b.g).abs() < 0.02 && (a.b - b.b).abs() < 0.02
}

pub(crate) fn ink(rt: &Runtime<State>, key: &str) -> Color {
    element(rt, key).text_color.unwrap_or_else(|| panic!("{key} has no text colour"))
}

pub(crate) fn caret_x(rt: &Runtime<State>) -> f32 {
    rt.presented(keys::CARET).expect("the caret is on screen").0[0]
}

pub(crate) fn command_p(rt: &mut Runtime<State>) {
    key_with(rt, Key::Command('p'), Mods { cmd: true, shift: true, ..Mods::default() });
    settle(rt, 0.3);
}

/// Where the element keyed `key` is drawn and how opaque, mid-transition included.
pub(crate) fn drawn(rt: &Runtime<State>, key: &str) -> ([f32; 4], f32) {
    rt.presented(key).unwrap_or_else(|| panic!("{key:?} is not on screen"))
}
