//! Headless UI tests: the real app in a Rune `Runtime` with no window, driven by keys and
//! pointer presses on a virtual clock. They prove the input path end to end: a key reaches the
//! engine, the letter changes colour, the caret moves to the measured glyph position.

use rune::{Color, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use typhra::keys;
use typhra::state::{Screen, State};
use typhra::theme::Theme;
use typhra::theme::{CaretGlow, ErrorFx, Ignition, Surface, Tweak};
use typhra_core::{Mode, Motion, Phase};

const SIZE: (f32, f32) = (1100.0, 720.0);
const FRAME: f64 = 1.0 / 60.0;

fn app_with(setup: impl FnOnce(&mut State) + 'static) -> Runtime<State> {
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

fn app() -> Runtime<State> {
    // Fixed words make assertions about specific letters possible.
    app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Custom);
            x.custom_text = "the quick brown fox jumps over the lazy dog".into();
        })
    })
}

fn key(rt: &mut Runtime<State>, key: Key) {
    key_with(rt, key, Mods::default());
}

fn key_with(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(FRAME);
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

fn settle(rt: &mut Runtime<State>, seconds: f64) {
    for _ in 0..(seconds / FRAME).ceil() as usize {
        rt.frame(FRAME);
    }
}

fn element(rt: &Runtime<State>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no element keyed {key:?}"))
}

fn has(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("nothing to press at {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

fn close(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.02 && (a.g - b.g).abs() < 0.02 && (a.b - b.b).abs() < 0.02
}

fn ink(rt: &Runtime<State>, key: &str) -> Color {
    element(rt, key).text_color.unwrap_or_else(|| panic!("{key} has no text colour"))
}

fn caret_x(rt: &Runtime<State>) -> f32 {
    rt.presented(keys::CARET).expect("the caret is on screen").0[0]
}

#[test]
fn a_typed_letter_lights_up_and_the_caret_moves_past_it() {
    let mut rt = app();
    let theme = Theme::default_theme();
    assert!(close(ink(&rt, &keys::letter(0, 0)), theme.sub), "untyped text is quiet");
    let start = caret_x(&rt);

    type_text(&mut rt, "t");
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.session.phase, Phase::Running);
    assert!(close(ink(&rt, &keys::letter(0, 0)), theme.text), "a correct letter brightens");
    assert!(close(ink(&rt, &keys::letter(0, 1)), theme.sub), "the next one waits");

    // The caret rests on the left edge of the next letter, as measured, not as assumed.
    let next = element(&rt, &keys::letter(0, 1)).rect;
    let caret = rt.presented(keys::CARET).unwrap().0;
    assert!(caret[0] > start + 5.0, "the caret moved: {start} -> {}", caret[0]);
    assert!((caret[0] + 1.5 - next[0]).abs() < 1.0, "caret {} vs next letter {}", caret[0], next[0]);
}

#[test]
fn a_wrong_key_turns_the_letter_red_and_backspace_takes_it_back() {
    let mut rt = app();
    let theme = Theme::default_theme();
    type_text(&mut rt, "tx");
    settle(&mut rt, 0.5);
    assert!(close(ink(&rt, &keys::letter(0, 1)), theme.error), "a wrong letter is red");
    assert_eq!(element(&rt, &keys::letter(0, 1)).text.as_deref(), Some("h"), "and still shows what should have been typed");

    key(&mut rt, Key::Backspace);
    settle(&mut rt, 0.5);
    assert!(close(ink(&rt, &keys::letter(0, 1)), theme.sub));
    assert_eq!(rt.state.session.input[0], ['t']);
}

#[test]
fn extra_letters_appear_after_the_word_and_push_the_next_one_along() {
    let mut rt = app();
    let before = element(&rt, &keys::word(1)).target[0];
    type_text(&mut rt, "thexx");
    settle(&mut rt, 0.6);
    assert_eq!(element(&rt, &keys::letter(0, 4)).text.as_deref(), Some("x"));
    assert!(close(ink(&rt, &keys::letter(0, 4)), Theme::default_theme().error_extra));
    assert!(element(&rt, &keys::word(1)).target[0] > before + 10.0, "the next word made room");
}

#[test]
fn option_or_control_backspace_deletes_the_whole_word() {
    let mut rt = app();
    type_text(&mut rt, "the qui");
    key_with(&mut rt, Key::Backspace, Mods { alt: true, ..Mods::default() });
    assert!(rt.state.session.input[1].is_empty());
    type_text(&mut rt, "qu");
    key_with(&mut rt, Key::Backspace, Mods { ctrl: true, ..Mods::default() });
    assert!(rt.state.session.input[1].is_empty());
    assert_eq!(rt.state.session.cursor.word, 1);
}

#[test]
fn command_chords_are_not_typed() {
    let mut rt = app();
    key_with(&mut rt, Key::Text("t".into()), Mods { cmd: true, ..Mods::default() });
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert!(rt.state.session.events.is_empty());
}

#[test]
fn the_chrome_hides_while_typing_and_returns_after_a_pause() {
    let mut rt = app();
    assert!(element(&rt, keys::MODE_BAR).opacity > 0.99);
    type_text(&mut rt, "the ");
    settle(&mut rt, 0.6);
    assert!(element(&rt, keys::MODE_BAR).opacity < 0.05, "the mode bar fades out while typing");
    assert!(element(&rt, keys::LIVE).opacity > 0.95, "the live numbers show instead");

    settle(&mut rt, 4.0);
    assert!(element(&rt, keys::MODE_BAR).opacity > 0.95, "stop typing and it fades back");
    assert_eq!(rt.state.session.phase, Phase::Running, "the test is still running");
}

#[test]
fn tab_then_enter_starts_the_next_test_and_so_does_escape() {
    let mut rt = app_with(|_| {});
    let words: Vec<String> = rt.state.session.words.iter().take(10).map(|w| w.text()).collect();
    let first = words[0].clone();
    type_text(&mut rt, &first);
    settle(&mut rt, 0.6);
    assert!(element(&rt, keys::RESET).opacity < 0.05, "the reset button is hidden while typing");
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.6);
    assert_eq!(rt.state.session.phase, Phase::Running, "tab alone only focuses the reset button");
    assert!(element(&rt, keys::RESET).opacity > 0.95, "which it brings up");

    // Any other key drops the focus and is typed.
    type_text(&mut rt, " ");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.session.phase, Phase::Running);

    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.session.phase, Phase::Idle, "tab then enter starts a test");
    let next: Vec<String> = rt.state.session.words.iter().take(10).map(|w| w.text()).collect();
    assert_ne!(next, words, "with new words");

    key(&mut rt, Key::Escape);
    let newer: Vec<String> = rt.state.session.words.iter().take(10).map(|w| w.text()).collect();
    assert_ne!(newer, next, "escape starts a new test too");

    // Enter on its own, with no tab before it, does nothing to a word test.
    key(&mut rt, Key::Enter);
    let same: Vec<String> = rt.state.session.words.iter().take(10).map(|w| w.text()).collect();
    assert_eq!(same, newer);
}

#[test]
fn finishing_the_words_shows_the_result() {
    let mut rt = app();
    // A couple of frames a key: about 180 WPM, a pace a person could type.
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 2.0);
    let outcome = rt.state.outcome.as_ref().expect("a finished test has an outcome");
    assert_eq!(outcome.record.result.accuracy, 100.0);
    assert_eq!(outcome.record.result.chars.correct, 35);
    assert!(has(&rt, keys::WORD_CHART) && has(&rt, &keys::word_bar(0)) && has(&rt, keys::CHART_AVERAGE), "the word chart is there");
    let shown = element(&rt, keys::RESULT_WPM).text.unwrap_or_default();
    assert_eq!(shown, format!("{:.0}", outcome.record.result.wpm.round()));
    assert_eq!(element(&rt, keys::RESULT_MISTAKES).text.as_deref(), Some("0"));
    assert_eq!(rt.state.history.results.len(), 1, "and it is in the history");

    // Pointing at an action names it; moving away clears the name.
    let (x, y) = rt.find(keys::WATCH_REPLAY).expect("the replay action is there");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.1);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Watch the replay"));
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.4);
    assert!(!has(&rt, keys::TOOLTIP), "moving away takes the label down");

    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.1);
    assert_eq!(rt.state.screen, Screen::Results, "tab on the results focuses \"next test\"");
    assert!(element(&rt, keys::NEXT_TEST).focused);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Next test"), "the focused icon is named under it");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.screen, Screen::Typing, "and enter starts the next test");
    assert_eq!(rt.state.session.phase, Phase::Idle);
}

#[test]
fn a_time_test_ends_when_the_clock_runs_out() {
    let mut rt = app_with(|s| s.update_settings(|x| x.set_mode(Mode::Time(15))));
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first);
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.timer_text.get().as_ref(), "15");
    settle(&mut rt, 5.0);
    let left: u32 = rt.state.timer_text.get().parse().unwrap();
    assert!((9..=10).contains(&left), "the timer counts down without the view rebuilding: {left}");
    settle(&mut rt, 11.0);
    assert_eq!(rt.state.screen, Screen::Results);
    let result = &rt.state.outcome.as_ref().unwrap().record.result;
    assert_eq!(result.duration, 15.0, "exactly the limit, whenever the last frame came");
    assert_eq!(result.mode, Mode::Time(15));
}

#[test]
fn lines_scroll_so_the_active_line_stays_in_the_middle() {
    let mut rt = app_with(|s| s.update_settings(|x| x.set_mode(Mode::Words(100))));
    let words_top = element(&rt, keys::WORDS).rect[1];
    let line_height = element(&rt, &keys::line(1)).target[1] - element(&rt, &keys::line(0)).target[1];
    assert!(line_height > 20.0);
    let first_line_y = element(&rt, &keys::line(0)).target[1];
    assert!((first_line_y - words_top).abs() < 0.5);

    // Type until the cursor is on the third line.
    let text: Vec<String> = rt.state.session.words.iter().map(|w| w.text()).collect();
    let mut typed = 0;
    while typed < text.len() && !has(&rt, &keys::line(4)) {
        type_text(&mut rt, &text[typed]);
        key(&mut rt, Key::Text(" ".into()));
        typed += 1;
    }
    settle(&mut rt, 1.0);
    assert!(typed > 10, "it took a couple of lines of words: {typed}");
    // The line holding the cursor is the middle of the three visible ones.
    let caret = rt.presented(keys::CARET).unwrap().0;
    let middle = words_top + line_height;
    assert!((caret[1] - middle).abs() < line_height * 0.5, "caret y {} vs middle line {middle}", caret[1]);
    // And the first line has slid out above the block.
    let gone = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&keys::line(0)));
    assert!(gone.is_none_or(|e| e.target[1] < words_top - 1.0 || e.exiting));
}

#[test]
fn the_caret_follows_real_glyph_positions_in_a_proportional_font() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Custom);
            x.custom_text = "illuminate wide mammoth".into();
            x.font_family = "Inter".into();
            x.motion = Motion::Off;
        })
    });
    settle(&mut rt, 0.1);
    let widths: Vec<f32> = (0..10).map(|j| element(&rt, &format!("0:{j}")).rect[2]).collect();
    let (narrow, wide) = (widths[0], widths[3]);
    assert!(wide > narrow * 1.8, "i and m differ in a proportional font: {narrow} vs {wide}");

    for (j, c) in "illuminate".chars().enumerate() {
        key(&mut rt, Key::Text(c.to_string()));
        rt.frame(FRAME);
        let caret = rt.presented(keys::CARET).unwrap().0;
        let cell = element(&rt, &format!("0:{j}")).rect;
        let edge = cell[0] + cell[2];
        assert!((caret[0] + 1.5 - edge).abs() < 1.0, "after {c:?}: caret {} vs glyph edge {edge}", caret[0]);
    }
}

#[test]
fn with_motion_off_the_caret_lands_at_once() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Custom);
            x.custom_text = "the quick brown fox".into();
            x.motion = Motion::Off;
        })
    });
    key(&mut rt, Key::Text("t".into()));
    let caret = element(&rt, keys::CARET);
    assert!((caret.rect[0] - caret.target[0]).abs() < 0.5, "no spring: {:?} vs {:?}", caret.rect, caret.target);

    // With the default motion the same key leaves the caret mid-flight a frame later.
    let mut rt = app();
    key(&mut rt, Key::Text("t".into()));
    let caret = element(&rt, keys::CARET);
    assert!((caret.rect[0] - caret.target[0]).abs() > 1.0, "the caret springs: {:?} vs {:?}", caret.rect, caret.target);
}

#[test]
fn the_mode_bar_switches_mode_and_starts_a_new_test() {
    let mut rt = app_with(|_| {});
    assert_eq!(rt.state.settings.mode, Mode::Time(30));
    press(&mut rt, &keys::mode("words"));
    assert_eq!(rt.state.settings.mode, Mode::Words(25));
    assert_eq!(rt.state.session.words.len(), 25);
    press(&mut rt, &keys::words(10));
    assert_eq!(rt.state.session.words.len(), 10);
    press(&mut rt, &keys::mode("time"));
    press(&mut rt, &keys::time(60));
    assert_eq!(rt.state.settings.mode, Mode::Time(60));
    press(&mut rt, keys::OPT_PUNCTUATION);
    assert!(rt.state.settings.punctuation);
    // The choice was saved.
    assert_eq!(rt.state.store.settings().mode, Mode::Time(60));
    assert!(rt.state.store.settings().punctuation);
    // And pressing a control did not steal the keyboard from the test.
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first[..1]);
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn settings_change_the_theme_and_persist() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.3);
    press(&mut rt, &keys::theme("paper"));
    settle(&mut rt, 1.0);
    assert_eq!(rt.state.settings.theme, "paper");
    assert!(close(element(&rt, keys::PAGE).fill, rt.state.theme().bg), "the page took the theme's background");
    assert!(!rt.state.theme().dark);
    assert_eq!(rt.state.store.settings().theme, "paper");

    // The rows further down are below the fold: bring them into view as a person would.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("font-size")));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::FONT_LARGER);
    assert_eq!(rt.state.settings.font_size, 30.0);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("motion")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::option("motion", "off"));
    assert_eq!(rt.state.settings.motion, Motion::Off);

    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Typing, "escape goes back to the test");
}

#[test]
fn typing_on_settings_searches_them_and_escape_clears_the_search() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    assert!(has(&rt, &keys::setting("theme")) && has(&rt, &keys::setting("sound")));

    // Typing with nothing focused lands in the search field.
    type_text(&mut rt, "caret");
    settle(&mut rt, 0.3);
    assert_eq!(rt.state.settings_query.text, "caret");
    assert!(element(&rt, keys::SETTINGS_SEARCH).focused, "the search field took the keyboard");
    assert!(has(&rt, &keys::setting("caret")) && has(&rt, &keys::setting("caret-glow")));
    assert!(!has(&rt, &keys::setting("theme")) && !has(&rt, &keys::setting("sound")), "settings that do not match are hidden");
    assert_eq!(rt.state.session.phase, Phase::Idle, "nothing reached the test");

    // An option's label finds its setting, and the section heading comes with it.
    rt.update(|s, _| s.settings_query = rune::TextEdit::new("dvorak"));
    settle(&mut rt, 0.3);
    assert!(has(&rt, &keys::setting("layout")) && !has(&rt, &keys::setting("caret")));

    rt.update(|s, _| s.settings_query = rune::TextEdit::new("zzzz"));
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::SETTINGS_NONE));

    // Escape clears the search first, then leaves the field, then leaves the screen.
    key(&mut rt, Key::Escape);
    settle(&mut rt, 0.3);
    assert_eq!(rt.state.settings_query.text, "");
    assert!(has(&rt, &keys::setting("theme")));
    assert_eq!(rt.state.screen, Screen::Settings);
    key(&mut rt, Key::Escape);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Typing);
}

#[test]
fn the_settings_search_spans_the_page_and_stays_put_while_the_list_scrolls() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 1.0);
    let box_before = drawn(&rt, keys::SETTINGS_SEARCH_BOX).0;
    let rule = drawn(&rt, &keys::setting("word-list")).0;
    assert!((box_before[2] - rule[2]).abs() < 1.0, "as wide as the settings: {box_before:?} vs {rule:?}");
    let reset_before = drawn(&rt, &keys::setting("reset")).0;

    rt.update(|_, tx| tx.scroll_into_view(keys::setting("reset")));
    settle(&mut rt, 1.0);
    assert!(drawn(&rt, &keys::setting("reset")).0[1] < reset_before[1] - 100.0, "the list scrolled");
    assert_eq!(drawn(&rt, keys::SETTINGS_SEARCH_BOX).0, box_before, "the search did not move");
}

#[test]
fn leaving_settings_forgets_the_search() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    type_text(&mut rt, "sound");
    press(&mut rt, keys::NAV_STATS);
    assert_eq!(rt.state.settings_query.text, "");
}

#[test]
fn the_on_screen_keyboard_is_off_by_default_and_follows_the_keys() {
    let rt = app();
    assert!(!has(&rt, keys::KEYBOARD));
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Custom);
            x.custom_text = "the quick".into();
            x.show_keyboard = true;
        })
    });
    assert!(has(&rt, keys::KEYBOARD));
    let accent = Theme::default_theme().accent;
    // The next key is hinted before anything is typed.
    assert!(element(&rt, &keys::key_cap('t')).border_color.is_some_and(|c| close(c, accent)));
    key(&mut rt, Key::Text("t".into()));
    settle(&mut rt, 0.05);
    let lit = element(&rt, &keys::key_cap('t')).fill;
    assert!(lit.r > 0.5, "the pressed key lights: {lit:?}");
    settle(&mut rt, 0.5);
    assert!(!close(element(&rt, &keys::key_cap('t')).fill, accent), "and lets go");
    assert!(element(&rt, &keys::key_cap('h')).border_color.is_some_and(|c| close(c, accent)), "the hint moved on");
}

#[test]
fn a_new_best_is_announced() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.set_mode(Mode::Words(10)));
        typhra::demo::finish(s, typhra::demo::Typist::flawless(50.0));
        s.new_test();
        typhra::demo::finish(s, typhra::demo::Typist::flawless(90.0));
    });
    settle(&mut rt, 0.2);
    assert!(rt.state.outcome.as_ref().unwrap().pb.is_new_best());
    assert!(has(&rt, keys::PB_BADGE));
    settle(&mut rt, 1.0);
    assert!(element(&rt, keys::PB_UNDERLINE).rect[2] > 40.0);
    assert!(!has(&rt, &keys::spark(0)));
}

fn command_p(rt: &mut Runtime<State>) {
    key_with(rt, Key::Command('p'), Mods { cmd: true, shift: true, ..Mods::default() });
    settle(rt, 0.3);
}

#[test]
fn the_command_palette_runs_commands_from_the_keyboard() {
    let mut rt = app();
    command_p(&mut rt);
    assert!(has(&rt, keys::PALETTE));
    assert_eq!(rt.presented_focus_key(), Some(keys::PALETTE_INPUT), "the query field has the keyboard");

    // Typing goes to the query, not to the test underneath.
    type_text(&mut rt, "theme pap");
    assert_eq!(rt.state.palette_query.text, "theme pap");
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert!(has(&rt, &keys::command("theme: paper")));
    assert!(!has(&rt, &keys::command("theme: slate")));

    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.settings.theme, "paper");
    assert!(!has(&rt, keys::PALETTE), "running a command closes the palette");

    // And the keyboard is back with the test.
    type_text(&mut rt, "t");
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn the_palette_moves_with_arrows_and_closes_with_escape() {
    let mut rt = app();
    command_p(&mut rt);
    type_text(&mut rt, "mode: time");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.palette_index, 2);
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.palette_index, 1);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.settings.mode, Mode::Time(30), "the second time mode");

    command_p(&mut rt);
    key(&mut rt, Key::Escape);
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::PALETTE));
    assert_eq!(rt.state.settings.mode, Mode::Time(30), "escape changes nothing");
}

#[test]
fn custom_text_is_edited_in_a_dialog_and_becomes_the_test() {
    let mut rt = app_with(|_| {});
    press(&mut rt, &keys::mode("custom"));
    press(&mut rt, keys::CUSTOM_EDIT);
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::CUSTOM_TEXT_DIALOG));
    type_text(&mut rt, "hello brave new world");
    assert_eq!(rt.state.custom_edit.text, "hello brave new world");
    press(&mut rt, keys::CUSTOM_SAVE);
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::CUSTOM_TEXT_DIALOG));
    assert_eq!(rt.state.settings.custom_text, "hello brave new world");
    assert_eq!(rt.state.session.words.len(), 4);
    assert_eq!(rt.state.store.settings().custom_text, "hello brave new world");
    type_text(&mut rt, "h");
    assert_eq!(rt.state.session.phase, Phase::Running, "the keyboard went back to the test");
}

#[test]
fn a_theme_can_be_imported_from_json_and_bad_json_says_why() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.3);
    rt.update(|_, tx| tx.scroll_into_view(keys::THEME_IMPORT));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::THEME_IMPORT);
    settle(&mut rt, 0.3);
    type_text(&mut rt, "{ nope");
    press(&mut rt, keys::IMPORT_SAVE);
    assert!(has(&rt, keys::THEME_IMPORT_ERROR));
    assert!(has(&rt, keys::THEME_IMPORT_DIALOG), "the dialog stays open on an error");

    rt.update(|s, _| {
        s.import_edit = rune::TextEdit::new(r##"{"name":"Mint","light":{"bg":"#f2fbf6","text":"#10231a","accent":"#0f9d68"}}"##)
    });
    rt.frame(FRAME);
    press(&mut rt, keys::IMPORT_SAVE);
    settle(&mut rt, 0.8);
    assert!(!has(&rt, keys::THEME_IMPORT_DIALOG));
    assert_eq!(rt.state.settings.theme, "mint");
    assert!(has(&rt, &keys::theme("mint")));
    assert!(rt.state.store.custom_themes().is_some_and(|json| json.contains("Mint")), "and it is saved");

    press(&mut rt, &keys::theme_remove("mint"));
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.settings.theme, "navy", "removing the active theme falls back to the default");
    assert!(!has(&rt, &keys::theme("mint")));
}

#[test]
fn the_stats_screen_shows_history_bests_and_the_heatmap() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.screen, Screen::Stats);
    for key in [keys::SUMMARY, keys::BESTS, keys::TRENDS, keys::HEATMAP, keys::HISTORY, &keys::key_cap('a')] {
        assert!(has(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, keys::SUM_TESTS).label.as_deref().or(Some("")).map(|_| ()), Some(()));
    let texts: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t == "12"), "the test count is shown");
    assert!(texts.iter().any(|t| t.contains("english 200")), "history rows name their test");

    // An empty history explains itself instead of showing empty charts.
    let mut rt = app();
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::STATS_EMPTY));
}

#[test]
fn a_replay_types_the_test_again_and_returns_to_the_result() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    settle(&mut rt, 1.5);
    let duration = rt.state.outcome.as_ref().unwrap().record.result.duration;
    press(&mut rt, keys::WATCH_REPLAY);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert!(has(&rt, keys::REPLAY_BAR));
    assert!(rt.state.session.events.len() <= 1, "the text starts over");

    settle(&mut rt, duration * 0.5);
    let midway = rt.state.session.events.len();
    assert!(midway > 5 && midway < 43, "halfway through, about half the keys are in: {midway}");
    press(&mut rt, &keys::replay_speed(4.0));
    settle(&mut rt, duration + 1.5);
    assert_eq!(rt.state.screen, Screen::Results, "it ends back on the result");
    assert!(rt.state.replay.is_none());
    assert_eq!(rt.state.history.results.len(), 1, "and nothing new was recorded");

    // A key during a replay stops it.
    press(&mut rt, keys::WATCH_REPLAY);
    settle(&mut rt, 0.3);
    key(&mut rt, Key::Text("x".into()));
    assert_eq!(rt.state.screen, Screen::Results);
}

#[test]
fn a_glowing_theme_lights_the_typed_line_and_nothing_crackles() {
    let custom = |theme: &'static str| {
        app_with(move |s| {
            s.update_settings(|x| {
                x.set_mode(Mode::Custom);
                x.custom_text = "the quick brown fox".into();
                x.theme = theme.into();
            })
        })
    };
    let mut rt = custom("rune");
    assert!(!has(&rt, keys::TRAIL), "nothing glows before the test starts");
    type_text(&mut rt, "thx");
    rt.frame(FRAME);
    assert!(has(&rt, keys::TRAIL), "the typed line glows");
    // The old loud effects are gone: no zap on a mistake, no word flash, no lamp or flame.
    for gone in ["zap", "flash", "lamp", "flame"] {
        assert!(!has(&rt, gone), "{gone}");
    }

    let mut rt = custom("slate");
    type_text(&mut rt, "thx");
    rt.frame(FRAME);
    assert!(!has(&rt, keys::TRAIL), "a plain theme's typed letters don't glow");
}

#[test]
fn no_effect_reaches_the_letters_still_to_be_typed() {
    // Every theme, with every look setting turned up: an edited copy of each.
    for theme in Theme::builtin() {
        let id = theme.id.clone();
        let mut rt = app_with(move |s| {
            s.update_settings(|x| {
                x.set_mode(Mode::Custom);
                x.custom_text = "the quick brown fox jumps over the lazy dog again and again".into();
                x.theme = id;
            });
            for tweak in [
                Tweak::Ignition(Ignition::Glow),
                Tweak::Mistakes(ErrorFx::Ember),
                Tweak::Caret(CaretGlow::Glow),
                Tweak::Surface(Surface::Grain),
            ] {
                s.tweak_theme(tweak);
            }
        });
        type_text(&mut rt, "the quick bx");
        settle(&mut rt, 0.6);
        let caret = rt.presented(keys::CARET).unwrap().0;
        let word = element(&rt, &keys::word(2)).rect;
        let window = element(&rt, keys::TRAIL_WINDOW).rect;
        let id = &rt.state.theme().id;
        assert!(window[0] + window[2] <= caret[0] + caret[2] + 0.5, "{id}: the light stops at the caret: {window:?} vs {caret:?}");
        assert!(
            window[1] >= word[1] - 0.5 && window[1] + window[3] <= word[1] + word[3] + 0.5,
            "{id}: the light stays on the active line: {window:?} vs {word:?}"
        );
        // The letters still to be typed sit wholly outside it.
        for j in 2..5 {
            let glyph = element(&rt, &format!("2:{j}")).rect;
            assert!(glyph[0] >= window[0] + window[2] - 0.5, "{id}: letter {j} is under the light");
        }
        for gone in ["zap", "flash", "lamp", "flame"] {
            assert!(!has(&rt, gone), "{id}: {gone}");
        }
    }
}

#[test]
fn the_pace_ghost_races_at_the_personal_best() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Words(25));
            x.pace_ghost = true;
        });
        typhra::demo::finish(s, typhra::demo::Typist::flawless(60.0));
        s.new_test();
    });
    assert!(!has(&rt, keys::GHOST), "nothing moves before the test starts");
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first[..1]);
    settle(&mut rt, 1.0);
    let early = rt.presented(keys::GHOST).expect("the ghost runs once the test does").0[0];
    settle(&mut rt, 1.0);
    let later = rt.presented(keys::GHOST).unwrap().0[0];
    // About 60 WPM is five characters a second: several character widths in a second.
    let cell = element(&rt, &keys::letter(0, 0)).rect[2];
    let travelled = (later - early) / cell;
    assert!((3.5..7.0).contains(&travelled), "the ghost moved {travelled:.1} characters in a second");
    assert!(element(&rt, keys::GHOST).inert, "and it never takes the pointer");

    // With no best to race, or with the setting off, there is no ghost.
    let mut rt = app_with(|s| s.update_settings(|x| x.pace_ghost = true));
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first[..1]);
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::GHOST));
}

#[test]
fn dropping_frames_pauses_gpu_effects_for_the_session_only() {
    let mut s = State::ephemeral(9);
    s.update_settings(|x| x.theme = "rune".into());
    s.pause_gpu_effects();
    assert!(s.gpu_effects(), "a headless run never judges frame times");

    s.headless = false;
    s.pause_gpu_effects();
    assert!(!s.gpu_effects());
    assert_eq!(s.settings.theme, "rune", "the theme is untouched");
    assert!(s.notice.as_ref().is_some_and(|(message, _)| message.contains("frames were dropping")));

    // Choosing a theme is a decision that lifts the pause.
    s.update_settings(|x| x.theme = "neon".into());
    assert!(s.gpu_effects());
}

#[test]
fn keycaps_are_plastic_on_a_theme_that_says_so() {
    let keyboard = |theme: &'static str| {
        app_with(move |s| {
            s.update_settings(|x| {
                x.show_keyboard = true;
                x.theme = theme.into();
            })
        })
    };
    let rt = keyboard("rune");
    assert!(has(&rt, &keys::plastic('a')) && has(&rt, &keys::plastic(' ')));
    let rt = keyboard("navy");
    assert!(has(&rt, &keys::key_cap('a')) && !has(&rt, &keys::plastic('a')));
}

#[test]
fn changing_a_built_in_theme_makes_an_edited_copy() {
    let mut rt = app_with(|s| s.update_settings(|x| x.theme = "rune".into()));
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("typed-letters")));
    settle(&mut rt, 1.0);

    // Choosing what the preset already has changes nothing.
    press(&mut rt, &keys::option("ignition", "glow"));
    assert_eq!(rt.state.settings.theme, "rune");

    press(&mut rt, &keys::option("ignition", "plain"));
    assert_eq!(rt.state.settings.theme, "rune-edited", "the change went to a copy");
    assert_eq!(rt.state.theme().name, "Rune (edited)");
    assert_eq!(rt.state.theme().ignition, Ignition::Plain);
    let rune = rt.state.themes.iter().find(|t| t.id == "rune").unwrap();
    assert_eq!(rune.ignition, Ignition::Glow, "the preset is as it was");

    // The next change edits the same copy, and it is all saved.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("mistakes")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::option("mistakes", "underline"));
    assert_eq!(rt.state.theme().error_fx, ErrorFx::Underline);
    assert_eq!(rt.state.settings.theme, "rune-edited");
    assert_eq!(rt.state.themes.iter().filter(|t| t.custom).count(), 1);
    let stored = Theme::custom_from_json(&rt.state.store.custom_themes().unwrap(), &Theme::builtin());
    assert_eq!(stored.len(), 1);
    assert_eq!((stored[0].ignition, stored[0].error_fx), (Ignition::Plain, ErrorFx::Underline));
    assert_eq!(stored[0].surface, Surface::Grain, "what was not changed is kept");

    // A colour opens a picker; it changes the copy too.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("colours")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::colour("accent"));
    assert!(has(&rt, keys::COLOR_PICKER));
    rt.state.tweak_theme(Tweak::Color(typhra::theme::ColorSlot::Accent, rune::oklch(0.6, 0.2, 260.0)));
    rt.frame(FRAME);
    assert_eq!(rt.state.settings.theme, "rune-edited");
    assert!(has(&rt, keys::COLOR_PICKER), "the picker stays open while you edit");
}

#[test]
fn the_selection_pill_follows_the_chosen_mode() {
    let mut rt = app_with(|_| {});
    let inside = |rt: &Runtime<State>, pill: &str, chip: &str| {
        let (p, c) = (element(rt, pill).target, element(rt, chip).target);
        (p[0] - c[0]).abs() < 1.0 && (p[2] - c[2]).abs() < 1.0
    };
    assert!(inside(&rt, &keys::selected(keys::MODE_GROUP), "mode-time"));
    assert!(inside(&rt, &keys::selected(keys::PARAM_GROUP), "time-30"));
    press(&mut rt, &keys::mode("words"));
    settle(&mut rt, 1.0);
    assert!(inside(&rt, &keys::selected(keys::MODE_GROUP), "mode-words"), "the pill moved to the new mode");
    assert!(inside(&rt, &keys::selected(keys::PARAM_GROUP), "words-25"));
    // Zen has no parameter to choose, so no second pill.
    press(&mut rt, &keys::mode("zen"));
    settle(&mut rt, 1.0);
    assert!(!has(&rt, &keys::selected(keys::PARAM_GROUP)));
    // The pill is decoration: it never takes the press meant for the chip under it.
    assert!(element(&rt, &keys::selected(keys::MODE_GROUP)).inert);
}

#[test]
fn glass_gets_a_mesh_background_and_a_frosted_mode_bar() {
    let themed = |theme: &'static str| app_with(move |s| s.update_settings(|x| x.theme = theme.into()));
    let rt = themed("glass");
    assert!(has(&rt, keys::MESH));
    assert!(element(&rt, keys::MODE_BAR).backdrop_blur > 1.0, "the mode bar frosts what is behind it");

    // With GPU effects paused there is nothing behind it to frost, and on a flat theme never.
    let mut rt = themed("glass");
    rt.update(|s, _| s.gpu_paused = true);
    rt.frame(FRAME);
    assert!(!has(&rt, keys::MESH));
    assert_eq!(element(&rt, keys::MODE_BAR).backdrop_blur, 0.0);
    let rt = themed("slate");
    assert!(!has(&rt, keys::MESH));
    assert_eq!(element(&rt, keys::MODE_BAR).backdrop_blur, 0.0);
}

#[test]
fn a_new_best_counts_up_before_the_big_celebration() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Words(10));
            x.theme = "rune".into();
            x.show_live_wpm = true;
        });
        typhra::demo::finish(s, typhra::demo::Typist::flawless(50.0));
        s.new_test();
    });
    // Type the second test by hand, faster, so the finish happens in the running app.
    let text: Vec<String> = rt.state.session.words.iter().map(|w| w.text()).collect();
    for c in text.join(" ").chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.04);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    assert!(rt.state.outcome.as_ref().unwrap().pb.is_new_best());
    assert_eq!(rt.state.outcome.as_ref().unwrap().stage, 0);
    settle(&mut rt, 0.15);
    let first: u32 = element(&rt, keys::RESULT_WPM).text.unwrap().parse().unwrap();
    settle(&mut rt, 0.25);
    let outcome = rt.state.outcome.as_ref().unwrap();
    let later: u32 = element(&rt, keys::RESULT_WPM).text.unwrap().parse().unwrap();
    assert!(0 < first && first < later && later < outcome.record.result.wpm.round() as u32);
    settle(&mut rt, 0.55);
    assert!(has(&rt, keys::PB_BADGE) && has(&rt, &keys::spark(0)));
    assert!(has(&rt, keys::PB_UNDERLINE));
    settle(&mut rt, 2.0);
    // The headline landed where the results put it, showing the real number.
    let shown = element(&rt, keys::RESULT_WPM);
    assert_eq!(shown.text.unwrap_or_default(), format!("{:.0}", rt.state.outcome.as_ref().unwrap().record.result.wpm.round()));
    assert!((shown.rect[0] - shown.target[0]).abs() < 0.5 && (shown.rect[1] - shown.target[1]).abs() < 0.5);
}

#[test]
fn the_theme_sound_setting_follows_the_theme() {
    use typhra_core::SoundPack;
    let mut s = State::ephemeral(3);
    assert_eq!(s.sound_pack(), SoundPack::Off, "sound is off by default");
    s.update_settings(|x| x.sound = SoundPack::Theme);
    assert_eq!(s.sound_pack(), SoundPack::Thock, "slate thocks");
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.sound_pack(), SoundPack::Stone);
    s.update_settings(|x| x.theme = "neon".into());
    assert_eq!(s.sound_pack(), SoundPack::Synth);
    // A pack chosen by name wins over the theme.
    s.update_settings(|x| x.sound = SoundPack::Typewriter);
    assert_eq!(s.sound_pack(), SoundPack::Typewriter);
}

#[test]
fn the_theme_font_setting_follows_the_theme() {
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "terminal".into());
    assert_eq!(s.font_family(), "VT323", "the font follows the theme by default");
    s.fonts_dirty = false;
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.font_family(), "Crimson Text");
    assert!(s.fonts_dirty, "a theme with another font swaps the slots");
    // A font chosen by name wins over the theme.
    s.update_settings(|x| x.font_family = "Inter".into());
    s.fonts_dirty = false;
    s.update_settings(|x| x.theme = "terminal".into());
    assert_eq!(s.font_family(), "Inter");
    assert!(!s.fonts_dirty, "nothing to swap");
}

#[test]
fn round_icons_from_an_older_version_become_a_new_theme() {
    use typhra_core::IconStyle;
    use typhra_storage::{MemoryStorage, Storage, Store};
    let open = |settings: &str| {
        let memory = MemoryStorage::new();
        memory.save("settings", settings).unwrap();
        State::with_store(Store::new(Box::new(memory)), 3)
    };
    let s = open(r#"{"version":1,"theme":"rune","icons":"round"}"#);
    assert_eq!((s.theme().id.as_str(), s.theme().icons), ("rune-edited", IconStyle::Round));
    assert!(s.theme().custom);
    assert_eq!(s.themes.iter().find(|t| t.id == "rune").unwrap().icons, IconStyle::Cut, "rune stays as it was");
    assert!(s.notice.as_ref().is_some_and(|(m, _)| m.contains("Rune (edited)")), "{:?}", s.notice);
    // Saved: the next launch finds the new theme and no old choice to act on again.
    let saved = s.store.settings();
    assert_eq!((saved.theme.as_str(), saved.legacy_icons), ("rune-edited", None));
    // On a theme that is round already, or with cut chosen, nothing new is made.
    for settings in [r#"{"version":1,"theme":"glass","icons":"round"}"#, r#"{"version":1,"theme":"rune","icons":"cut"}"#] {
        let s = open(settings);
        assert!(!s.theme().custom && s.notice.is_none(), "{settings}");
    }
}

#[test]
fn icons_are_part_of_the_theme() {
    use typhra::theme::Tweak;
    use typhra_core::IconStyle;
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "glass".into());
    assert_eq!(s.theme().icons, IconStyle::Round);
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.theme().icons, IconStyle::Cut);
    // Changing them makes the user's own copy of the theme, like any other look setting.
    s.tweak_theme(Tweak::Icons(IconStyle::Round));
    assert_eq!((s.theme().id.as_str(), s.theme().icons), ("rune-edited", IconStyle::Round));
    assert_eq!(s.themes.iter().find(|t| t.id == "rune").unwrap().icons, IconStyle::Cut, "the preset stays as it was");
}

#[test]
fn practise_the_slow_words_starts_a_drill_from_the_last_result() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    settle(&mut rt, 2.0);
    press(&mut rt, keys::PRACTISE_SLOW);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(rt.state.session.mode, Mode::Custom, "a drill never counts towards a best");
    let drill: Vec<String> = rt.state.session.words.iter().map(|w| w.text()).collect();
    assert_eq!(drill.len(), 24, "six words, four times each: {drill:?}");
    assert!(drill.iter().all(|w| "the quick brown fox jumps over the lazy dog".split(' ').any(|x| x == w)));
    assert!(drill.windows(2).all(|pair| pair[0] != pair[1]), "no word twice in a row: {drill:?}");
}

#[test]
fn tab_moves_through_the_controls_and_enter_presses_the_focused_one() {
    let mut rt = app();
    assert!(!rt.state.has_focus);
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert!(rt.state.has_focus, "the first tab focuses the reset button");

    // On from the reset button: the logo, the menu (Practice, Stats, Settings), then the mode bar.
    for _ in 0..5 {
        key(&mut rt, Key::Tab);
        settle(&mut rt, 0.1);
    }
    assert!(!rt.state.settings.punctuation);
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.2);
    assert!(rt.state.settings.punctuation, "enter pressed the punctuation toggle");

    // Shift+Tab goes back to the menu; Enter on Settings opens it.
    key_with(&mut rt, Key::Tab, Mods { shift: true, ..Mods::default() });
    settle(&mut rt, 0.1);
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.2);
    assert_eq!(rt.state.screen, Screen::Settings);
}

#[test]
fn the_logo_takes_you_home_to_practice() {
    let mut rt = app();
    rt.state.go(Screen::Stats);
    settle(&mut rt, 1.0);
    press(&mut rt, keys::LOGO);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(element(&rt, keys::LOGO).role, "link");
}

#[test]
fn the_restart_button_starts_a_new_test() {
    let mut rt = app_with(|_| {});
    let words = |rt: &Runtime<State>| -> Vec<String> { rt.state.session.words.iter().take(10).map(|w| w.text()).collect() };
    let first = words(&rt);
    let typed = first[0].clone();
    type_text(&mut rt, &typed);
    // The buttons hide while a test runs; Tab brings them up.
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.6);
    assert_eq!(element(&rt, keys::RESET).label.as_deref(), Some("Restart"));
    press(&mut rt, keys::RESET);
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert_ne!(words(&rt), first, "with new words");
}

#[test]
fn repeat_this_test_on_the_results_loads_the_same_words() {
    let mut rt = app();
    let words = |rt: &Runtime<State>| -> Vec<String> { rt.state.session.words.iter().map(|w| w.text()).collect() };
    let taken = words(&rt);
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 1.0);
    press(&mut rt, keys::REPEAT_TEST);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(rt.state.session.phase, Phase::Idle, "nothing typed yet");
    assert_eq!(words(&rt), taken, "the same words as the test just taken");
}

fn hover(rt: &mut Runtime<State>, button: &str) {
    let (x, y) = rt.find(button).unwrap_or_else(|| panic!("no {button}"));
    rt.pointer_move(x, y);
    settle(rt, 0.05);
}

#[test]
fn a_pointed_icon_plays_its_move_and_again_each_time() {
    let mut rt = app();
    settle(&mut rt, 0.5);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)), "at rest it is the still drawing");
    let place = drawn(&rt, &keys::icon(keys::NAV_STATS)).0;
    hover(&mut rt, keys::NAV_STATS);
    assert!(
        has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)) && !has(&rt, &keys::icon(keys::NAV_STATS)),
        "pointed at, it is the drawing that moves"
    );
    assert_eq!(drawn(&rt, &keys::icon_playing(keys::NAV_STATS, 1)).0, place, "in the same place: the parts move, not the icon");
    assert_eq!(
        rt.presented_pose(&keys::icon_playing(keys::NAV_STATS, 1)).map(|p| (p.scale(), p.rotation())),
        Some((1.0, 0.0)),
        "and neither grown nor turned"
    );
    // Leaving early lets the move finish; the still drawing is back once it has.
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.05);
    assert!(has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)), "the move is not cut short");
    settle(&mut rt, 1.2);
    hover(&mut rt, keys::NAV_SETTINGS);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)) && has(&rt, &keys::icon_playing(keys::NAV_SETTINGS, 1)));
    hover(&mut rt, keys::NAV_STATS);
    assert!(has(&rt, &keys::icon_playing(keys::NAV_STATS, 2)), "pointing at it again plays the move again");
}

#[test]
fn with_motion_off_icons_do_not_move() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.5);
    hover(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.8);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)) && !has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)));
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Stats"), "but it is still named");
}

#[test]
fn the_menu_is_icons_named_when_focused() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    assert!(!has(&rt, keys::TOOLTIP), "nothing is named at rest");
    // The reset button, then the logo, then the menu.
    for _ in 0..3 {
        key(&mut rt, Key::Tab);
    }
    settle(&mut rt, 0.2);
    assert!(element(&rt, keys::NAV_TEST).focused);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Practice"));
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Stats"));
}

#[test]
fn typing_takes_the_keyboard_back_from_a_focused_control() {
    let mut rt = app();
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert!(rt.state.has_focus);
    type_text(&mut rt, "t");
    settle(&mut rt, 0.2);
    assert_eq!(rt.state.session.phase, Phase::Running);
    assert!(!rt.state.has_focus, "the first letter drops the focus");
}

/// Where the element keyed `key` is drawn and how opaque, mid-transition included.
fn drawn(rt: &Runtime<State>, key: &str) -> ([f32; 4], f32) {
    rt.presented(key).unwrap_or_else(|| panic!("{key:?} is not on screen"))
}

#[test]
fn a_screen_comes_in_from_the_side_it_sits_on_in_the_menu() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    press(&mut rt, keys::NAV_SETTINGS);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.12);
    // Settings is to the right of Practice: it starts a little to the right and see-through.
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x > 1.0, "still travelling in from the right: {x}");
    assert!(opacity < 0.9, "still fading in: {opacity}");
    settle(&mut rt, 1.0);
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x.abs() < 0.5 && opacity > 0.99, "at rest in its place: {x}, {opacity}");
    assert!(!has(&rt, keys::TYPING), "the old screen is gone");

    // Stats is to the left of Settings, so it comes in from the left, with its heading.
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.12);
    assert!(drawn(&rt, keys::STATS_EMPTY).0[0] < element(&rt, keys::STATS_EMPTY).target[0] - 1.0);
    assert!(drawn(&rt, keys::TITLE_STATS).1 < 0.9);
    settle(&mut rt, 1.0);
    assert!(drawn(&rt, keys::TITLE_STATS).1 > 0.99);
}

#[test]
fn the_timed_result_is_stationary_while_the_chart_reveals() {
    let mut rt = app_with(|s| s.update_settings(|x| x.set_mode(Mode::Time(15))));
    let words = rt.state.session.words.iter().take(4).map(|w| w.text()).collect::<Vec<_>>();
    type_text(&mut rt, &words.join(" "));
    while rt.state.screen == Screen::Typing && rt.state.clock < 16.0 {
        rt.frame(FRAME);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 0.05);
    let ([_, y, ..], opacity) = drawn(&rt, keys::RESULTS);
    assert!((y - element(&rt, keys::RESULTS).target[1]).abs() < 0.5 && opacity > 0.99);
    // The chart waits for the typing screen to go, then its bars come up left to right.
    let height = |rt: &Runtime<State>, key: &str| drawn(rt, key).0[3];
    assert_eq!(height(&rt, &keys::word_bar(0)), 0.0);
    settle(&mut rt, 0.17);
    assert!(height(&rt, &keys::word_bar(0)) > 0.0, "the first bar is on its way up");
    assert_eq!(height(&rt, &keys::word_bar(3)), 0.0, "the last has not started");
    let (x, y) = rt.find(keys::NEXT_TEST).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Next test"), "pointing at an action names it mid-reveal");
    settle(&mut rt, 0.8);
    for bar in [keys::word_bar(0), keys::word_bar(3)] {
        assert!((height(&rt, &bar) - element(&rt, &bar).target[3]).abs() < 0.5, "{bar} settles at its height");
    }
    let average = drawn(&rt, keys::CHART_AVERAGE).0[2];
    assert!((average - element(&rt, keys::WORD_CHART).target[2]).abs() < 0.5, "the average line is ruled all the way across");
    assert!(drawn(&rt, keys::CHART_AVERAGE_LABEL).1 > 0.99);
    press(&mut rt, keys::NEXT_TEST);
    let first_key = rt.state.session.expected().unwrap();
    key(&mut rt, Key::Text(first_key.to_string()));
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn a_screen_changed_from_the_command_palette_still_comes_in() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    command_p(&mut rt);
    type_text(&mut rt, "settings");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.12);
    assert!(drawn(&rt, keys::SETTINGS).1 < 0.9, "fading in, though the palette's commits are instant");
}

#[test]
fn with_motion_off_screens_cut() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.2);
    press(&mut rt, keys::NAV_SETTINGS);
    rt.frame(FRAME);
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x.abs() < 0.5 && opacity > 0.99, "there at once: {x}, {opacity}");
    assert!(rt.presented(keys::TYPING).is_none_or(|(_, opacity)| opacity < 0.01), "and the old screen is not");
}

fn double_press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("nothing to press at {key:?}"));
    rt.pointer_move(x, y);
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    rt.frame(FRAME);
}

fn edited_rune_in_settings() -> Runtime<State> {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "rune".into());
        s.tweak_theme(Tweak::Ignition(Ignition::Plain));
    });
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("theme")));
    settle(&mut rt, 1.0);
    rt
}

#[test]
fn double_clicking_your_own_theme_renames_it_in_place() {
    let mut rt = edited_rune_in_settings();
    // Built-in themes keep their name: a double-click only chooses them.
    double_press(&mut rt, &keys::theme("neon"));
    assert!(!rt.state.renaming_theme && !has(&rt, keys::THEME_RENAME));
    press(&mut rt, &keys::theme("rune-edited"));

    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    assert!(has(&rt, keys::THEME_RENAME), "the swatch's label became a field");
    assert_eq!(rt.state.theme_name.text, "Rune (edited)");
    for _ in 0.."(edited)".len() {
        key(&mut rt, Key::Backspace);
    }
    type_text(&mut rt, "by night");
    assert_eq!(rt.state.screen, Screen::Settings, "typing in the field never starts a test");
    assert_eq!(rt.state.theme().name, "Rune (edited)", "nothing changes until Enter");
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.1);
    assert!(!rt.state.renaming_theme && !has(&rt, keys::THEME_RENAME));
    assert_eq!(rt.state.theme().name, "Rune by night");
    assert_eq!(rt.state.settings.theme, "rune-edited", "the id stays, so nothing loses track of it");
    let stored = Theme::custom_from_json(&rt.state.store.custom_themes().unwrap(), &Theme::builtin());
    assert_eq!((stored[0].id.as_str(), stored[0].name.as_str()), ("rune-edited", "Rune by night"));

    // Escape puts the name back and stays on settings.
    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    type_text(&mut rt, "zzz");
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Settings);
    assert!(!rt.state.renaming_theme);
    assert_eq!(rt.state.theme().name, "Rune by night");

    // A name in use keeps the field open after Enter and says why.
    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    for _ in 0.."Rune by night".len() {
        key(&mut rt, Key::Backspace);
    }
    type_text(&mut rt, "slate");
    key(&mut rt, Key::Enter);
    assert!(rt.state.renaming_theme, "still open to fix it");
    assert!(rt.state.notice.as_ref().is_some_and(|(message, _)| message.contains("already called")));
    // Clicking away gives up on it.
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.1);
    assert!(!rt.state.renaming_theme);
    assert_eq!(rt.state.theme().name, "Rune by night");
}

#[test]
fn the_palette_can_rename_your_own_theme() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "rune".into());
        s.tweak_theme(Tweak::Ignition(Ignition::Plain));
    });
    command_p(&mut rt);
    type_text(&mut rt, "rename");
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.screen, Screen::Settings);
    assert!(has(&rt, keys::THEME_RENAME));
    type_text(&mut rt, " 2");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.theme().name, "Rune (edited) 2");
}

#[test]
fn a_theme_name_must_be_new_and_not_empty() {
    let mut s = State::ephemeral(5);
    assert!(s.rename_theme("Mine").is_err(), "a built-in theme keeps its name");
    s.update_settings(|x| x.theme = "neon".into());
    s.tweak_theme(Tweak::Caret(CaretGlow::Plain));
    assert!(s.rename_theme("  ").is_err());
    assert!(s.rename_theme("slate").unwrap_err().contains("already called"));
    assert!(s.rename_theme("Neon (edited)").is_ok(), "its own name is fine");
    assert!(s.rename_theme("  Night drive ").is_ok());
    assert_eq!(s.theme().name, "Night drive");
}

#[test]
fn copying_a_theme_as_json_brings_it_back_through_import() {
    let clipboard = rune::clipboard::memory();
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "glass".into());
        s.tweak_theme(Tweak::Surface(Surface::Grain));
        s.tweak_theme(Tweak::Mistakes(ErrorFx::Ember));
        s.rename_theme("Frost").unwrap();
    });
    rt.use_clipboard(&clipboard);
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("theme")));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::THEME_COPY);
    settle(&mut rt, 0.1);
    let json = clipboard.text().expect("the theme is on the clipboard").to_string();
    assert!(rt.state.notice.as_ref().is_some_and(|(message, _)| message.contains("copied")));

    // Into a fresh app, as on another device.
    let mut other = State::ephemeral(6);
    other.import_theme(&json).unwrap();
    let t = other.theme();
    assert_eq!(t.name, "Frost");
    assert_eq!((t.surface, t.error_fx, t.ignition), (Surface::Grain, ErrorFx::Ember, Ignition::Glow));
    assert_eq!(t.accent.hex(), rt.state.theme().accent.hex());

    // A built-in theme copies too, every setting written out.
    let s = State::ephemeral(7);
    let v: serde_json::Value = serde_json::from_str(&s.theme_json()).unwrap();
    assert_eq!(v["name"], "Navy");
    assert_eq!(v["effects"]["caret"], "plain");
}

#[test]
fn a_word_bar_springs_up_and_names_its_word_when_pointed_at() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    // The first bar's turn comes once the typing screen has gone, and then it is on its way
    // up, not there in one jump.
    settle(&mut rt, 0.24);
    let ([_, _, _, h], _) = drawn(&rt, &keys::word_bar(0));
    let full = element(&rt, &keys::word_bar(0)).target[3];
    assert!(full > 0.0 && h > 0.0 && h < full - 0.5, "mid-rise: drawn {h} of {full}");
    settle(&mut rt, 1.5);
    let ([_, _, _, h], _) = drawn(&rt, &keys::word_bar(0));
    assert!((h - element(&rt, &keys::word_bar(0)).target[3]).abs() < 0.5, "and it settles at its height");

    // Pointing at a bar names its word over it; the next bar along takes over the label.
    let (x, y) = rt.find(&keys::word_bar_hover(1)).expect("the bar has a hover zone");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.as_deref(), Some("quick"));
    let detail = element(&rt, keys::BAR_TOOLTIP_DETAIL).text.unwrap_or_default();
    assert!(detail.contains("wpm") && detail.contains("no mistakes"), "{detail}");
    let (x, y) = rt.find(&keys::word_bar_hover(2)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.as_deref(), Some("brown"));
    assert!(rt.state.bar_tip.as_ref().is_some_and(|t| t.index == 2));
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.4);
    assert!(rt.state.bar_tip.is_none() && !has(&rt, keys::BAR_TOOLTIP), "moving away takes the label down");
}

#[test]
fn a_trend_bar_gives_its_test_when_pointed_at() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 1.2);
    let (x, y) = rt.find(&keys::trend_hover(keys::TREND_WPM, 3)).expect("the trend bar has a hover zone");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    let title = element(&rt, keys::BAR_TOOLTIP_TITLE).text.unwrap_or_default();
    assert!(title.ends_with(" wpm"), "{title}");
    let detail = element(&rt, keys::BAR_TOOLTIP_DETAIL).text.unwrap_or_default();
    assert!(detail.contains("% accurate"), "{detail}");
    let (x, y) = rt.find(&keys::trend_hover(keys::TREND_ACC, 3)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.unwrap_or_default().ends_with("% accurate"));
}
