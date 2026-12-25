use super::*;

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

/// Turns Caps Lock on or off as a window does: the state changes and a frame comes, with no key.
fn caps_lock(rt: &mut Runtime<State>, on: bool) {
    rt.set_key_modifier_state(rune::KeyModifierState::default().with_caps_lock(on));
    settle(rt, 0.5);
}

#[test]
fn caps_lock_shows_a_warning_over_the_passage_until_it_is_off() {
    let mut rt = app();
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::CAPS_WARNING));
    let words = element(&rt, keys::WORDS).rect;

    caps_lock(&mut rt, true);
    let ([_, y, _, h], opacity) = drawn(&rt, keys::CAPS_WARNING);
    assert!(opacity > 0.95, "it shows before anything is typed");
    assert!(y + h <= words[1], "over the passage, not on it");
    let bar = element(&rt, keys::MODE_BAR).rect;
    assert!(y >= bar[1] + bar[3], "and under the mode bar");
    assert_eq!(element(&rt, keys::WORDS).rect, words, "nothing moves to make room");

    type_text(&mut rt, "THE");
    settle(&mut rt, 0.5);
    assert!(drawn(&rt, keys::CAPS_WARNING).1 > 0.95, "it stays while the rest of the page hides");

    caps_lock(&mut rt, false);
    assert!(!has(&rt, keys::CAPS_WARNING));
}

#[test]
fn the_caps_lock_warning_belongs_to_the_typing_screen() {
    let mut rt = app();
    caps_lock(&mut rt, true);
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.6);
    assert!(!has(&rt, keys::CAPS_WARNING), "there is nothing to type on Stats");
    press(&mut rt, keys::NAV_TEST);
    settle(&mut rt, 0.6);
    assert!(has(&rt, keys::CAPS_WARNING), "it is back while Caps Lock is still on");
    command_p(&mut rt);
    assert!(!has(&rt, keys::CAPS_WARNING), "and out of the way of the palette");
}
