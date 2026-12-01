use super::*;

#[test]
fn the_mode_bar_switches_mode_and_starts_a_new_test() {
    let mut rt = app_with(|_| {});
    assert_eq!(rt.state.settings.mode, Mode::Time(30));
    press(&mut rt, "mode-words");
    assert_eq!(rt.state.settings.mode, Mode::Words(25));
    assert_eq!(rt.state.session.words.len(), 25);
    press(&mut rt, "words-10");
    assert_eq!(rt.state.session.words.len(), 10);
    press(&mut rt, "mode-time");
    press(&mut rt, "time-60");
    assert_eq!(rt.state.settings.mode, Mode::Time(60));
    press(&mut rt, "opt-punctuation");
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
fn the_selection_pill_follows_the_chosen_mode() {
    let mut rt = app_with(|_| {});
    let inside = |rt: &Runtime<State>, pill: &str, chip: &str| {
        let (p, c) = (element(rt, pill).target, element(rt, chip).target);
        (p[0] - c[0]).abs() < 1.0 && (p[2] - c[2]).abs() < 1.0
    };
    assert!(inside(&rt, "mode-selected", "mode-time"));
    assert!(inside(&rt, "param-selected", "time-30"));
    press(&mut rt, "mode-words");
    settle(&mut rt, 1.0);
    assert!(inside(&rt, "mode-selected", "mode-words"), "the pill moved to the new mode");
    assert!(inside(&rt, "param-selected", "words-25"));
    // Zen has no parameter to choose, so no second pill.
    press(&mut rt, "mode-zen");
    settle(&mut rt, 1.0);
    assert!(!has(&rt, "param-selected"));
    // The pill is decoration: it never takes the press meant for the chip under it.
    assert!(element(&rt, "mode-selected").inert);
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
    press(&mut rt, "logo");
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(element(&rt, "logo").role, "link");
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
    assert_eq!(element(&rt, "reset").label.as_deref(), Some("Restart"));
    press(&mut rt, "reset");
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert_ne!(words(&rt), first, "with new words");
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
    assert!(has(&rt, "nav-stats-icon"), "at rest it is the still drawing");
    let place = drawn(&rt, "nav-stats-icon").0;
    hover(&mut rt, "nav-stats");
    assert!(has(&rt, "nav-stats-icon-1") && !has(&rt, "nav-stats-icon"), "pointed at, it is the drawing that moves");
    assert_eq!(drawn(&rt, "nav-stats-icon-1").0, place, "in the same place: the parts move, not the icon");
    assert_eq!(rt.presented_pose("nav-stats-icon-1").map(|p| (p.scale(), p.rotation())), Some((1.0, 0.0)), "and neither grown nor turned");
    // Leaving early lets the move finish; the still drawing is back once it has.
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.05);
    assert!(has(&rt, "nav-stats-icon-1"), "the move is not cut short");
    settle(&mut rt, 1.2);
    hover(&mut rt, "nav-settings");
    assert!(has(&rt, "nav-stats-icon") && has(&rt, "nav-settings-icon-1"));
    hover(&mut rt, "nav-stats");
    assert!(has(&rt, "nav-stats-icon-2"), "pointing at it again plays the move again");
}

#[test]
fn with_motion_off_icons_do_not_move() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.5);
    hover(&mut rt, "nav-stats");
    settle(&mut rt, 0.8);
    assert!(has(&rt, "nav-stats-icon") && !has(&rt, "nav-stats-icon-1"));
    assert_eq!(element(&rt, "tooltip-text").text.as_deref(), Some("Stats"), "but it is still named");
}

#[test]
fn the_menu_is_icons_named_when_focused() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    assert!(!has(&rt, "tooltip"), "nothing is named at rest");
    // The reset button, then the logo, then the menu.
    for _ in 0..3 {
        key(&mut rt, Key::Tab);
    }
    settle(&mut rt, 0.2);
    assert!(element(&rt, "nav-test").focused);
    assert_eq!(element(&rt, "tooltip-text").text.as_deref(), Some("Practice"));
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert_eq!(element(&rt, "tooltip-text").text.as_deref(), Some("Stats"));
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

#[test]
fn a_screen_comes_in_from_the_side_it_sits_on_in_the_menu() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    press(&mut rt, "nav-settings");
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.12);
    // Settings is to the right of Practice: it starts a little to the right and see-through.
    let ([x, ..], opacity) = drawn(&rt, "settings");
    assert!(x > 1.0, "still travelling in from the right: {x}");
    assert!(opacity < 0.9, "still fading in: {opacity}");
    settle(&mut rt, 1.0);
    let ([x, ..], opacity) = drawn(&rt, "settings");
    assert!(x.abs() < 0.5 && opacity > 0.99, "at rest in its place: {x}, {opacity}");
    assert!(!has(&rt, "typing"), "the old screen is gone");

    // Stats is to the left of Settings, so it comes in from the left, with its heading.
    press(&mut rt, "nav-stats");
    settle(&mut rt, 0.12);
    assert!(drawn(&rt, "stats-empty").0[0] < element(&rt, "stats-empty").target[0] - 1.0);
    assert!(drawn(&rt, "title-stats").1 < 0.9);
    settle(&mut rt, 1.0);
    assert!(drawn(&rt, "title-stats").1 > 0.99);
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
    assert!(drawn(&rt, "settings").1 < 0.9, "fading in, though the palette's commits are instant");
}

#[test]
fn with_motion_off_screens_cut() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.2);
    press(&mut rt, "nav-settings");
    rt.frame(FRAME);
    let ([x, ..], opacity) = drawn(&rt, "settings");
    assert!(x.abs() < 0.5 && opacity > 0.99, "there at once: {x}, {opacity}");
    assert!(rt.presented("typing").is_none_or(|(_, opacity)| opacity < 0.01), "and the old screen is not");
}
